//! The way to a daemon: a gRPC channel over its control socket.

use std::path::PathBuf;

use hyper_util::rt::TokioIo;
use tokio::net::UnixStream;
use tonic::transport::{Channel, Endpoint};
use tower::service_fn;

use crate::wire;
use crate::wire::daemon_service_client::DaemonServiceClient;

/// A status reply with every peer in it stays far below this.
const LARGEST_REPLY: usize = 64 << 20;

pub(crate) type Client = DaemonServiceClient<Channel>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the daemon is not running")]
    Unreachable,
    #[error("{0}")]
    Refused(String),
    /// The daemon does this for root alone.
    #[error("{0}")]
    Reserved(String),
}

impl From<tonic::Status> for Error {
    fn from(status: tonic::Status) -> Self {
        match status.code() {
            tonic::Code::Unavailable => Self::Unreachable,
            // After its own words the daemon names a NetBird command to run as
            // root, which would reach the stock daemon and not this one.
            tonic::Code::PermissionDenied => {
                let said = status.message().split("\n\n").next().unwrap_or_default();
                Self::Reserved(said.to_owned())
            }
            _ => Self::Refused(status.message().to_owned()),
        }
    }
}

/// Connects on first use and again after the daemon restarts.
pub(crate) fn open(socket: PathBuf) -> Client {
    // The URI is a placeholder: the connector below ignores it.
    let channel = Endpoint::from_static("http://daemon.invalid").connect_with_connector_lazy(
        service_fn(move |_| {
            let socket = socket.clone();
            async move { UnixStream::connect(socket).await.map(TokioIo::new) }
        }),
    );
    DaemonServiceClient::new(channel).max_decoding_message_size(LARGEST_REPLY)
}

pub(crate) fn full_status() -> wire::StatusRequest {
    wire::StatusRequest {
        get_full_peer_status: true,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_root_alone_may_do_is_told_apart() {
        let status = tonic::Status::permission_denied(
            "enabling the SSH server requires administrator privileges\n\nsudo netbird up --allow-server-ssh",
        );
        let Error::Reserved(said) = Error::from(status) else {
            panic!("a refusal for want of root should be reserved");
        };
        assert_eq!(
            said,
            "enabling the SSH server requires administrator privileges"
        );
    }
}
