//! The channel between the Roost app and its helper.
//!
//! The helper runs as root and does the two things the app cannot: it runs one
//! NetBird daemon per connection for as long as the app runs, and it points the
//! system's DNS at the tunnels that are up. The app asks for changes over a Unix socket, one line of
//! JSON each way, and every answer is the whole [`Fleet`] as it then stands.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

/// Only root and members of `admin` can open it.
pub const SOCKET: &str = "/var/run/roost-helper.sock";

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Request {
    Fleet,
    /// The app is running, until the connection this came over closes. The
    /// daemons run only while some app is.
    Attend,
    #[serde(rename_all = "camelCase")]
    Add {
        name: String,
        management_url: String,
    },
    Remove {
        id: u16,
    },
    /// Replaces the domains the user sends into this connection on top of the network's own.
    SetDomains {
        id: u16,
        domains: Vec<String>,
    },
}

/// Every connection the helper runs.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fleet {
    pub version: String,
    pub connections: Vec<Connection>,
}

/// One network: a NetBird daemon of its own with its own interface, port and state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: u16,
    pub name: String,
    pub management_url: String,
    /// Where the daemon takes commands.
    pub socket: PathBuf,
    pub interface: String,
    pub wireguard_port: u16,
    pub log: PathBuf,
    pub domains: Vec<Domain>,
}

/// A domain whose lookups belong to a connection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Domain {
    pub name: String,
    /// Added by the user, as opposed to announced by the network.
    pub custom: bool,
    /// Lookups go into the tunnel right now. False while the connection is down, or
    /// while another connection or someone else's resolver file holds the domain.
    pub active: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the helper is not running")]
    Absent,
    #[error("{0}")]
    Refused(String),
}

pub async fn ask(request: &Request) -> Result<Fleet, Error> {
    let (fleet, _) = exchange(Path::new(SOCKET), request).await?;
    Ok(fleet)
}

/// Tells the helper that the app is running, which is when it runs the daemons.
/// The helper takes the app for gone once the [`Attendance`] is dropped, or the
/// app dies with it.
pub async fn attend() -> Result<Attendance, Error> {
    Attendance::at(Path::new(SOCKET)).await
}

/// The app's place with the helper.
pub struct Attendance {
    helper: BufReader<UnixStream>,
}

impl Attendance {
    async fn at(socket: &Path) -> Result<Self, Error> {
        let (_, helper) = exchange(socket, &Request::Attend).await?;
        Ok(Self { helper })
    }

    /// Waits for the helper to go away, as it does when it is replaced or removed.
    pub async fn lost(mut self) {
        // The helper has no more to say, so the read ends when the helper does.
        let _ = tokio::io::copy(&mut self.helper, &mut tokio::io::sink()).await;
    }
}

/// Answers with the connection the answer came over, too.
async fn exchange(
    socket: &Path,
    request: &Request,
) -> Result<(Fleet, BufReader<UnixStream>), Error> {
    let stream = UnixStream::connect(socket)
        .await
        .map_err(|error| match error.kind() {
            ErrorKind::PermissionDenied => {
                Error::Refused("Managing connections takes an administrator account".to_owned())
            }
            _ => Error::Absent,
        })?;
    let mut stream = BufReader::new(stream);
    let fleet = converse(&mut stream, request)
        .await
        .ok_or(Error::Absent)?
        .map_err(Error::Refused)?;
    Ok((fleet, stream))
}

/// `None` when the helper went away mid-answer.
async fn converse(
    stream: &mut BufReader<UnixStream>,
    request: &Request,
) -> Option<Result<Fleet, String>> {
    let mut line = serde_json::to_vec(request).ok()?;
    line.push(b'\n');
    stream.write_all(&line).await.ok()?;
    let mut answer = String::new();
    stream.read_line(&mut answer).await.ok()?;
    serde_json::from_str(&answer).ok()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::net::UnixListener;
    use tokio::time::timeout;

    use super::*;

    #[test]
    fn attendance_lasts_until_the_helper_goes() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("helper.sock");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let listener = UnixListener::bind(&socket).unwrap();
            let helper = async {
                let (stream, _) = listener.accept().await.unwrap();
                let mut stream = BufReader::new(stream);
                let mut asked = String::new();
                stream.read_line(&mut asked).await.unwrap();
                let answer = b"{\"Ok\":{\"version\":\"1\",\"connections\":[]}}\n";
                stream.write_all(answer).await.unwrap();
                (asked, stream)
            };
            let (attendance, (asked, stream)) = tokio::join!(Attendance::at(&socket), helper);
            assert_eq!(asked, "{\"op\":\"attend\"}\n");

            let mut lost = Box::pin(attendance.unwrap().lost());
            let waited = timeout(Duration::from_millis(50), &mut lost).await;
            assert!(waited.is_err(), "the helper is still there");
            drop(stream);
            lost.await;
        });
    }
}
