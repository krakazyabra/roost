//! What Roost knows and does. The hub asks the helper which connections there
//! are and each connection's daemon how it is doing, and keeps the answers in
//! one [`Overview`] that the window and the tray both show. Connecting and
//! disconnecting run in the background and appear there as they go.

use std::collections::HashMap;
use std::mem;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use roost_helper::{Connection, Request, ask};
use roost_netbird::{Daemon, Settings, Snapshot, State};
use serde::Serialize;
use tokio::sync::{Notify, watch};
use tokio::task::{AbortHandle, spawn_blocking};
use tokio::time::{sleep, timeout};

use crate::elevate;

/// How long the daemons are left alone between two looks: while a connection is
/// on its way up or down, while the window is open, and while it is not.
const BRISK: Duration = Duration::from_millis(400);
const WATCHED: Duration = Duration::from_secs(2);
const UNWATCHED: Duration = Duration::from_secs(6);
/// A daemon slower than this to report is taken as not answering.
const PATIENCE: Duration = Duration::from_secs(3);
/// How long a helper that was just installed gets to start answering.
const STARTUP: Duration = Duration::from_secs(5);

const GONE: &str = "That connection no longer exists";

/// A notification. What it says comes as arguments, so nothing in it is read as script.
const NOTICE: [&str; 3] = [
    "on run argv",
    "display notification (item 2 of argv) with title \"Roost\" subtitle (item 1 of argv)",
    "end run",
];

/// Everything the window and the tray show.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Overview {
    helper: Helper,
    connections: Vec<Entry>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
enum Helper {
    Ready,
    /// Installed by another version of the app.
    Outdated,
    #[default]
    Absent,
    Refused {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Entry {
    #[serde(flatten)]
    connection: Connection,
    /// What the daemon reports; nothing while it does not answer.
    status: Option<Snapshot>,
    phase: Phase,
    /// Why the last connect or disconnect did not work.
    error: Option<String>,
}

/// Where a connection stands: its daemon's state and Roost's work on it, taken together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// The daemon does not answer.
    NotRunning,
    SignedOut,
    SessionExpired,
    Disconnected,
    Failed,
    Connecting,
    /// The network's sign-in page is open in the browser.
    AwaitingSignIn,
    Disconnecting,
    Connected,
}

impl Overview {
    /// Each connection's id, name and phase, in the order they are listed.
    pub fn phases(&self) -> impl Iterator<Item = (u16, &str, Phase)> {
        self.connections.iter().map(|entry| {
            (
                entry.connection.id,
                entry.connection.name.as_str(),
                entry.phase,
            )
        })
    }

    /// Something is about to change without anyone having to act. A daemon that
    /// does not answer is one: it is being started, as Roost opens or after a crash.
    fn in_motion(&self) -> bool {
        self.connections.iter().any(|entry| {
            matches!(
                entry.phase,
                Phase::NotRunning | Phase::Connecting | Phase::Disconnecting
            )
        })
    }
}

/// Roost's end of one connection.
struct Link {
    daemon: Daemon,
    /// The phase Roost's own work puts the connection in, for as long as that work lasts.
    busy: Option<Phase>,
    error: Option<String>,
    task: Option<AbortHandle>,
    /// Counts the operations started here, so that one which was replaced
    /// cannot report over its successor.
    operations: u64,
    /// Connected, and the user has asked for nothing else since.
    up: bool,
}

impl Link {
    fn to(socket: &Path) -> Self {
        Self {
            daemon: Daemon::at(socket),
            busy: None,
            error: None,
            task: None,
            operations: 0,
            up: false,
        }
    }

    fn phase(&self, status: Option<&Snapshot>) -> Phase {
        let Some(status) = status else {
            return Phase::NotRunning;
        };
        if let Some(busy) = self.busy {
            return busy;
        }
        match status.state() {
            State::Connected => Phase::Connected,
            State::Connecting => Phase::Connecting,
            State::LoginFailed => Phase::Failed,
            _ if self.error.is_some() => Phase::Failed,
            State::NeedsLogin => Phase::SignedOut,
            State::SessionExpired => Phase::SessionExpired,
            State::Idle => Phase::Disconnected,
        }
    }

    /// What to tell the user, when the connection has just gone down without being asked to.
    fn lost(&mut self, phase: Phase) -> Option<&'static str> {
        let said = match phase {
            Phase::Connected => {
                self.up = true;
                return None;
            }
            // On its way somewhere, or its daemon is being started again: not down yet.
            Phase::NotRunning
            | Phase::Connecting
            | Phase::AwaitingSignIn
            | Phase::Disconnecting => return None,
            Phase::SessionExpired => "The session has expired",
            Phase::SignedOut => "Signed out",
            Phase::Failed => "The connection failed",
            Phase::Disconnected => "Disconnected",
        };
        mem::take(&mut self.up).then_some(said)
    }

    fn stop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.busy = None;
    }
}

pub struct Hub {
    overview: watch::Sender<Overview>,
    links: Mutex<HashMap<u16, Link>>,
    /// One refresh at a time, so that an older picture never lands on a newer one.
    turn: tokio::sync::Mutex<()>,
    /// Cuts short the wait between two refreshes.
    poke: Notify,
    watched: AtomicBool,
}

impl Hub {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            overview: watch::Sender::new(Overview::default()),
            links: Mutex::default(),
            turn: tokio::sync::Mutex::default(),
            poke: Notify::new(),
            watched: AtomicBool::new(true),
        })
    }

    pub fn subscribe(&self) -> watch::Receiver<Overview> {
        self.overview.subscribe()
    }

    /// Keeps the overview current for as long as the app runs.
    pub async fn run(self: Arc<Self>) {
        loop {
            let pause = if self.refresh().await.in_motion() {
                BRISK
            } else if self.watched.load(Ordering::Relaxed) {
                WATCHED
            } else {
                UNWATCHED
            };
            tokio::select! {
                () = sleep(pause) => {}
                () = self.poke.notified() => {}
            }
        }
    }

    /// Whether anyone is looking; the daemons are asked less often while the window is away.
    pub fn attend(&self, watched: bool) {
        self.watched.store(watched, Ordering::Relaxed);
        self.poke.notify_one();
    }

    /// Asks the helper and every daemon afresh, and publishes what they say.
    pub async fn refresh(&self) -> Overview {
        let _turn = self.turn.lock().await;
        let (helper, fleet) = match ask(&Request::Fleet).await {
            Ok(fleet) if fleet.version == roost_helper::VERSION => {
                (Helper::Ready, fleet.connections)
            }
            Ok(fleet) => (Helper::Outdated, fleet.connections),
            Err(roost_helper::Error::Absent) => (Helper::Absent, Vec::new()),
            Err(roost_helper::Error::Refused(reason)) => (Helper::Refused { reason }, Vec::new()),
        };
        let reports: Vec<_> = self
            .daemons(&fleet)
            .into_iter()
            .map(|daemon| tokio::spawn(report(daemon)))
            .collect();
        let mut statuses = Vec::with_capacity(reports.len());
        for report in reports {
            statuses.push(report.await.ok().flatten());
        }
        let overview = Overview {
            helper,
            connections: self.entries(fleet, statuses),
        };
        self.overview.send_if_modified(|shown| {
            let changed = *shown != overview;
            if changed {
                shown.clone_from(&overview);
            }
            changed
        });
        overview
    }

    pub async fn install(&self) -> Result<(), String> {
        if elevate::helper("install", "Roost wants to install its helper.").await? {
            // launchd has started it, and it takes a moment to open its socket.
            let answering = async {
                while ask(&Request::Fleet).await.is_err() {
                    sleep(BRISK).await;
                }
            };
            let _ = timeout(STARTUP, answering).await;
            self.refresh().await;
        }
        Ok(())
    }

    /// Takes the helper away, and with it every connection and its sign-in.
    pub async fn uninstall(&self) -> Result<(), String> {
        if elevate::helper(
            "uninstall",
            "Roost wants to remove its helper and its connections.",
        )
        .await?
        {
            self.refresh().await;
        }
        Ok(())
    }

    /// Answers with the new connection's id.
    pub async fn add(&self, name: String, management_url: String) -> Result<u16, String> {
        // The helper stores the name trimmed, and no two connections share one.
        let wanted = name.trim().to_owned();
        let fleet = ask(&Request::Add {
            name,
            management_url,
        })
        .await
        .map_err(|error| error.to_string())?;
        self.refresh().await;
        let added = fleet
            .connections
            .iter()
            .find(|connection| connection.name == wanted);
        added
            .map(|connection| connection.id)
            .ok_or_else(|| GONE.to_owned())
    }

    pub async fn remove(&self, id: u16) -> Result<(), String> {
        ask(&Request::Remove { id })
            .await
            .map_err(|error| error.to_string())?;
        // Dropped here and not at the next refresh: the helper hands the id out again.
        if let Some(mut link) = self.links().remove(&id) {
            link.stop();
        }
        self.refresh().await;
        Ok(())
    }

    pub async fn set_domains(&self, id: u16, domains: Vec<String>) -> Result<(), String> {
        ask(&Request::SetDomains { id, domains })
            .await
            .map_err(|error| error.to_string())?;
        self.refresh().await;
        Ok(())
    }

    /// Connects in the background, through the browser when the network wants a
    /// sign-in and no setup key came along. The overview shows how it goes.
    pub fn connect(self: &Arc<Self>, id: u16, setup_key: Option<String>) -> Result<(), String> {
        let setup_key = setup_key
            .map(|key| key.trim().to_owned())
            .filter(|key| !key.is_empty());
        let hub = Arc::clone(self);
        self.begin(id, Phase::Connecting, move |daemon| async move {
            daemon
                .connect(setup_key.as_deref(), |page| hub.sign_in(id, page))
                .await
        })
    }

    /// Brings the connection down, or calls off a connect that is still under way.
    pub fn disconnect(self: &Arc<Self>, id: u16) -> Result<(), String> {
        self.begin(id, Phase::Disconnecting, |daemon| async move {
            daemon.disconnect().await
        })
    }

    /// Disconnects and forgets the sign-in.
    pub fn sign_out(self: &Arc<Self>, id: u16) -> Result<(), String> {
        self.begin(id, Phase::Disconnecting, |daemon| async move {
            daemon.sign_out().await
        })
    }

    /// Connects what is off and disconnects what is on, the way a switch would.
    pub fn toggle(self: &Arc<Self>, id: u16) -> Result<(), String> {
        let phase = self
            .overview
            .borrow()
            .phases()
            .find(|(other, ..)| *other == id)
            .map(|(.., phase)| phase);
        match phase.ok_or(GONE)? {
            Phase::Connected | Phase::Connecting | Phase::AwaitingSignIn => self.disconnect(id),
            Phase::NotRunning | Phase::Disconnecting => Ok(()),
            Phase::SignedOut | Phase::SessionExpired | Phase::Disconnected | Phase::Failed => {
                self.connect(id, None)
            }
        }
    }

    pub async fn route(&self, id: u16, network: &str, selected: bool) -> Result<(), String> {
        let outcome = self.daemon(id)?.route(network, selected).await;
        self.poke.notify_one();
        outcome.map_err(|error| error.to_string())
    }

    pub async fn settings(&self, id: u16) -> Result<Settings, String> {
        Settings::of(&self.daemon(id)?)
            .await
            .map_err(|error| error.to_string())
    }

    /// False when the change takes an administrator and the user backed out of the prompt.
    pub async fn configure(&self, id: u16, settings: &Settings) -> Result<bool, String> {
        match settings.save(&self.daemon(id)?).await {
            Ok(()) => Ok(true),
            Err(roost_netbird::Error::Reserved(_)) => {
                let socket = self.socket(id).ok_or(GONE)?;
                elevate::settings(&socket, settings).await
            }
            Err(error) => Err(error.to_string()),
        }
    }

    /// Replaces the connection's pre-shared key, or takes it away when `key` is empty.
    pub async fn pre_share(&self, id: u16, key: &str) -> Result<(), String> {
        Settings::pre_share(&self.daemon(id)?, key.trim())
            .await
            .map_err(|error| error.to_string())
    }

    /// Starts an operation on a connection in place of whatever ran there before.
    fn begin<W, F>(self: &Arc<Self>, id: u16, phase: Phase, work: W) -> Result<(), String>
    where
        W: FnOnce(Daemon) -> F,
        F: Future<Output = Result<(), roost_netbird::Error>> + Send + 'static,
    {
        let mut links = self.links();
        let link = links.get_mut(&id).ok_or(GONE)?;
        link.stop();
        link.operations += 1;
        let (hub, number, operation) =
            (Arc::clone(self), link.operations, work(link.daemon.clone()));
        let task = tokio::spawn(async move {
            let error = operation.await.err().map(|error| error.to_string());
            hub.settle(id, number, error);
        });
        link.task = Some(task.abort_handle());
        link.busy = Some(phase);
        link.error = None;
        // Whatever comes of it, the user asked for it.
        link.up = false;
        drop(links);
        self.poke.notify_one();
        Ok(())
    }

    fn settle(&self, id: u16, number: u64, error: Option<String>) {
        if let Some(link) = self.links().get_mut(&id)
            && link.operations == number
        {
            link.task = None;
            link.busy = None;
            link.error = error;
        }
        self.poke.notify_one();
    }

    /// The network wants the user to sign in on a page of its own.
    fn sign_in(&self, id: u16, page: &str) {
        if let Some(link) = self.links().get_mut(&id)
            && link.busy == Some(Phase::Connecting)
        {
            link.busy = Some(Phase::AwaitingSignIn);
        }
        self.poke.notify_one();
        // The address comes from the network; only a web page is handed to the system to open.
        if page.starts_with("https://") || page.starts_with("http://") {
            let page = page.to_owned();
            spawn_blocking(move || Command::new("/usr/bin/open").arg(page).status());
        }
    }

    fn socket(&self, id: u16) -> Option<PathBuf> {
        let overview = self.overview.borrow();
        let mut entries = overview.connections.iter();
        let entry = entries.find(|entry| entry.connection.id == id)?;
        Some(entry.connection.socket.clone())
    }

    fn daemon(&self, id: u16) -> Result<Daemon, String> {
        let links = self.links();
        let link = links.get(&id).ok_or(GONE)?;
        Ok(link.daemon.clone())
    }

    /// The daemon of every connection in the fleet, in its order. Links to
    /// connections that are gone end here.
    fn daemons(&self, fleet: &[Connection]) -> Vec<Daemon> {
        let mut links = self.links();
        links.retain(|id, link| {
            let stays = fleet.iter().any(|connection| connection.id == *id);
            if !stays {
                link.stop();
            }
            stays
        });
        fleet
            .iter()
            .map(|connection| {
                let link = links
                    .entry(connection.id)
                    .or_insert_with(|| Link::to(&connection.socket));
                link.daemon.clone()
            })
            .collect()
    }

    fn entries(&self, fleet: Vec<Connection>, statuses: Vec<Option<Snapshot>>) -> Vec<Entry> {
        let mut links = self.links();
        fleet
            .into_iter()
            .zip(statuses)
            .filter_map(|(connection, status)| {
                // Missing only when the connection was removed while its daemon was being asked.
                let link = links.get_mut(&connection.id)?;
                let phase = link.phase(status.as_ref());
                if let Some(said) = link.lost(phase) {
                    notify(&connection.name, said);
                }
                Some(Entry {
                    phase,
                    error: link.error.clone(),
                    connection,
                    status,
                })
            })
            .collect()
    }

    fn links(&self) -> MutexGuard<'_, HashMap<u16, Link>> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

async fn report(daemon: Daemon) -> Option<Snapshot> {
    timeout(PATIENCE, daemon.status()).await.ok()?.ok()
}

/// Tells the user about a connection, also while the window is closed.
fn notify(name: &str, said: &'static str) {
    let name = name.to_owned();
    spawn_blocking(move || {
        Command::new("/usr/bin/osascript")
            .args(NOTICE.iter().flat_map(|line| ["-e", line]))
            .args([name.as_str(), said])
            .status()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_connection_is_lost_when_it_goes_down_unasked() {
        let hub = Hub::new();
        hub.links().insert(1, Link::to(Path::new("/nowhere")));
        let lost = |phase| hub.links().get_mut(&1).and_then(|link| link.lost(phase));
        assert_eq!(lost(Phase::Disconnected), None);
        assert_eq!(lost(Phase::Connected), None);
        assert_eq!(lost(Phase::Connecting), None);
        assert_eq!(lost(Phase::SessionExpired), Some("The session has expired"));
        assert_eq!(lost(Phase::SessionExpired), None);
        assert_eq!(lost(Phase::Connected), None);
        hub.disconnect(1).unwrap();
        assert_eq!(lost(Phase::Disconnected), None);
    }
}
