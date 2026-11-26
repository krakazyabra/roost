//! Keeps the daemons and the DNS in line with the connections the user has, and
//! the daemons running only while the app is.

use std::collections::BTreeMap;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use roost_helper::{Connection, Domain, Fleet, Request, VERSION};
use roost_netbird::{Error as DaemonError, Instance, TunnelDns};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tokio::time::sleep;

use crate::launchd::{self, Job};
use crate::registry::{Record, Registry, STATE};
use crate::resolver::{self, Claim};

const NETBIRD: [&str; 3] = [
    "/opt/homebrew/bin/netbird",
    "/usr/local/bin/netbird",
    "/Applications/NetBird.app/Contents/MacOS/netbird",
];
const NO_NETBIRD: &str =
    "NetBird is not installed: there is no netbird in /opt/homebrew/bin or /usr/local/bin";
/// A daemon made now would run with no app there.
const NOBODY: &str = "The helper has not heard from Roost yet. Try again in a moment.";
/// How long a new daemon gets to open its socket.
const STARTUP: Duration = Duration::from_secs(20);

/// What the helper does when asked. The real thing takes root, so tests put
/// something else in its place.
pub trait Service {
    async fn handle(&self, request: Request) -> Result<Fleet, String>;

    /// An app that attended is not running any more.
    async fn leave(&self);
}

#[derive(Clone)]
pub struct Supervisor {
    state: Arc<Mutex<State>>,
}

struct State {
    registry: Registry,
    /// What each connected tunnel offers for DNS.
    tunnels: BTreeMap<u16, TunnelDns>,
    /// The domains `/etc/resolver` sends into a tunnel right now, with the connection each goes to.
    served: Vec<(u16, String)>,
    watchers: BTreeMap<u16, JoinHandle<()>>,
    /// How many apps are running. The daemons run while this is not zero.
    attending: usize,
}

impl Supervisor {
    /// Picks up the connections of the previous run. No app is there yet, so
    /// their daemons wait for one, whatever that run left running.
    pub async fn start() -> io::Result<Self> {
        let mut state = State::over(registry()?);
        state.halt();
        let supervisor = Self {
            state: Arc::new(Mutex::new(state)),
        };
        let watch = |record: &Record| supervisor.watch(record);
        supervisor.state.lock().await.follow(watch);
        Ok(supervisor)
    }
}

impl Service for Supervisor {
    /// One request at a time: adding a connection waits for its daemon to come
    /// up, and the rest wait with it rather than see a connection half made.
    async fn handle(&self, request: Request) -> Result<Fleet, String> {
        let mut state = self.state.lock().await;
        match request {
            Request::Fleet => {}
            Request::Attend => state.arrive(),
            Request::Add {
                name,
                management_url,
            } => {
                let watch = |record: &Record| self.watch(record);
                state.add(&name, &management_url, watch).await?;
            }
            Request::Remove { id } => state.remove(id)?,
            Request::SetDomains { id, domains } => state.set_domains(id, &domains)?,
        }
        Ok(state.fleet())
    }

    async fn leave(&self) {
        self.state.lock().await.leave();
    }
}

impl Supervisor {
    /// Follows a daemon so DNS tracks its tunnel, until the task is aborted.
    fn watch(&self, record: &Record) -> JoinHandle<()> {
        let (supervisor, slot) = (self.clone(), record.slot());
        let instance = Instance::at(record.socket());
        tokio::spawn(async move {
            let report = |dns| {
                let supervisor = supervisor.clone();
                async move { supervisor.tunnel(slot, dns).await }
            };
            instance.follow_dns(report).await;
        })
    }

    async fn tunnel(&self, slot: u16, dns: Option<TunnelDns>) {
        self.state.lock().await.tunnel(slot, dns);
    }
}

impl State {
    fn over(registry: Registry) -> Self {
        Self {
            registry,
            tunnels: BTreeMap::new(),
            served: Vec::new(),
            watchers: BTreeMap::new(),
            attending: 0,
        }
    }

    /// Has every connection followed by the task `watch` starts for it.
    fn follow(&mut self, watch: impl Fn(&Record) -> JoinHandle<()>) {
        let watchers = self
            .registry
            .iter()
            .map(|record| (record.slot(), watch(record)));
        self.watchers.extend(watchers);
    }

    /// What the connection's tunnel offers for DNS now, or `None` once it is down.
    fn tunnel(&mut self, slot: u16, dns: Option<TunnelDns>) {
        if self.tunnels.get(&slot) == dns.as_ref() {
            return;
        }
        match dns {
            Some(dns) => self.tunnels.insert(slot, dns),
            None => self.tunnels.remove(&slot),
        };
        self.sync_dns();
    }

    /// Makes a connection, followed by the task `watch` starts for it.
    async fn add(
        &mut self,
        name: &str,
        management_url: &str,
        watch: impl Fn(&Record) -> JoinHandle<()>,
    ) -> Result<(), String> {
        if self.attending == 0 {
            return Err(NOBODY.to_owned());
        }
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
            return Err("A connection needs a name of up to 64 characters".to_owned());
        }
        let management_url = management_url_from(management_url)?;
        let netbird = netbird().ok_or(NO_NETBIRD)?;

        let record = self.registry.add(name, &management_url).map_err(explain)?;
        if let Err(error) = launch(&record, netbird).await {
            discard(&record);
            let _ = self.registry.remove(record.slot());
            return Err(error);
        }
        self.watchers.insert(record.slot(), watch(&record));
        Ok(())
    }

    fn arrive(&mut self) {
        self.attending += 1;
        if self.attending == 1 {
            self.run();
        }
    }

    fn leave(&mut self) {
        self.attending -= 1;
        if self.attending == 0 {
            self.halt();
        }
    }

    /// Starts every connection's daemon. Each connects by itself if it is set to.
    fn run(&self) {
        let Some(netbird) = netbird() else {
            eprintln!("{NO_NETBIRD}");
            return;
        };
        for record in self.registry.iter() {
            if let Err(error) = job(record, netbird).start() {
                eprintln!("{}: {error}", record.label());
            }
        }
    }

    /// Stops every connection's daemon, and its tunnel and DNS with it. The
    /// sign-ins stay.
    fn halt(&mut self) {
        for record in self.registry.iter() {
            launchd::stop(&record.label());
        }
        self.tunnels.clear();
        self.sync_dns();
    }

    fn remove(&mut self, slot: u16) -> Result<(), String> {
        let record = self
            .registry
            .remove(slot)
            .map_err(explain)?
            .ok_or("There is no such connection")?;
        if let Some(watcher) = self.watchers.remove(&slot) {
            watcher.abort();
        }
        discard(&record);
        self.tunnels.remove(&slot);
        self.sync_dns();
        Ok(())
    }

    fn set_domains(&mut self, slot: u16, domains: &[String]) -> Result<(), String> {
        let mut cleaned = Vec::new();
        for domain in domains {
            let name = domain.trim().to_ascii_lowercase();
            let name = name.trim_start_matches("*.").trim_matches('.');
            if !resolver::is_domain(name) {
                return Err(format!("{domain} is not a domain name"));
            }
            cleaned.push(name.to_owned());
        }
        cleaned.sort();
        cleaned.dedup();
        if !self.registry.set_domains(slot, cleaned).map_err(explain)? {
            return Err("There is no such connection".to_owned());
        }
        self.sync_dns();
        Ok(())
    }

    fn sync_dns(&mut self) {
        let claims: Vec<Claim> = self
            .registry
            .iter()
            .filter_map(|record| {
                let tunnel = self.tunnels.get(&record.slot())?;
                Some(Claim {
                    slot: record.slot(),
                    resolver: tunnel.resolver,
                    domains: tunnel
                        .domains
                        .iter()
                        .chain(record.domains())
                        .cloned()
                        .collect(),
                })
            })
            .collect();
        match resolver::sync(Path::new(resolver::DIR), &claims) {
            Ok(served) => {
                if served.changed {
                    resolver::forget_cached_answers();
                }
                self.served = served.domains;
            }
            Err(error) => eprintln!("dns: {error}"),
        }
    }

    fn fleet(&self) -> Fleet {
        Fleet {
            version: VERSION.to_owned(),
            connections: self
                .registry
                .iter()
                .map(|record| self.describe(record))
                .collect(),
        }
    }

    fn describe(&self, record: &Record) -> Connection {
        let slot = record.slot();
        let announced = self
            .tunnels
            .get(&slot)
            .map(|tunnel| tunnel.domains.as_slice())
            .unwrap_or_default();
        let mut names: Vec<&String> = announced.iter().chain(record.domains()).collect();
        names.sort();
        names.dedup();
        let domains = names
            .into_iter()
            .map(|name| Domain {
                name: name.clone(),
                custom: record.domains().contains(name),
                active: self
                    .served
                    .iter()
                    .any(|(owner, served)| *owner == slot && served == name),
            })
            .collect();
        Connection {
            id: slot,
            name: record.name().to_owned(),
            management_url: record.management_url().to_owned(),
            socket: record.socket(),
            interface: record.interface(),
            wireguard_port: record.wireguard_port(),
            log: record.log(),
            domains,
        }
    }
}

/// Removes every connection and all that was made for them, for uninstalling.
pub fn disband() -> io::Result<()> {
    for record in registry()?.iter() {
        discard(record);
    }
    if resolver::sync(Path::new(resolver::DIR), &[])?.changed {
        resolver::forget_cached_answers();
    }
    Ok(())
}

fn registry() -> io::Result<Registry> {
    Registry::load(Path::new(STATE).join("connections.json"))
}

fn netbird() -> Option<&'static str> {
    NETBIRD.into_iter().find(|path| Path::new(path).is_file())
}

/// Starts a new connection's daemon and gives it the settings that keep it apart from the others.
async fn launch(record: &Record, netbird: &str) -> Result<(), String> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(record.state_dir())
        .map_err(explain)?;
    job(record, netbird).start().map_err(explain)?;

    let instance = Instance::at(record.socket());
    let mut waited = Duration::ZERO;
    loop {
        match instance
            .provision(
                record.management_url(),
                &record.interface(),
                record.wireguard_port(),
            )
            .await
        {
            Ok(()) => return Ok(()),
            Err(DaemonError::Unreachable) if waited < STARTUP => {
                sleep(Duration::from_millis(250)).await;
                waited += Duration::from_millis(250);
            }
            Err(DaemonError::Unreachable) => {
                return Err("The NetBird daemon did not start".to_owned());
            }
            Err(error) => return Err(error.to_string()),
        }
    }
}

/// The connection's daemon as launchd runs it.
fn job(record: &Record, netbird: &str) -> Job {
    Job {
        label: record.label(),
        arguments: [
            netbird,
            "service",
            "run",
            "--log-level",
            "info",
            "--daemon-addr",
            &format!("unix://{}", record.socket().display()),
            "--log-file",
            &record.log().to_string_lossy(),
        ]
        .map(str::to_owned)
        .to_vec(),
        environment: vec![
            (
                "NB_STATE_DIR",
                record.state_dir().to_string_lossy().into_owned(),
            ),
            // The daemon would otherwise write an SSH client config all daemons share.
            ("NB_DISABLE_SSH_CONFIG", "true".to_owned()),
            ("NB_ROUTE_PROTO_FLAG", record.route_flag().to_string()),
        ],
        output: record.output(),
        // Roost starts it, and only while it runs.
        at_boot: false,
    }
}

/// Stops the connection's daemon and deletes its keys, sign-in and logs.
fn discard(record: &Record) {
    launchd::stop(&record.label());
    let _ = fs::remove_dir_all(record.state_dir());
    for file in [record.socket(), record.log(), record.output()] {
        let _ = fs::remove_file(file);
    }
}

fn management_url_from(input: &str) -> Result<String, String> {
    let input = input.trim();
    let url = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let host = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or_default();
    if host.is_empty()
        || url.len() > 2048
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("The management URL should look like https://netbird.example.com".to_owned());
    }
    Ok(url)
}

fn explain(error: io::Error) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_added_while_no_app_runs() {
        let dir = tempfile::tempdir().unwrap();
        let registry = Registry::load(dir.path().join("connections.json")).unwrap();
        let mut state = State::over(registry);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let watch = |_: &Record| unreachable!("there is nothing to watch");
        let added = runtime.block_on(state.add("office", "https://netbird.example.com", watch));
        assert_eq!(added, Err(NOBODY.to_owned()));
        assert!(state.fleet().connections.is_empty());
    }
}
