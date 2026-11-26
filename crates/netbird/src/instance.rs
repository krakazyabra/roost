use std::path::PathBuf;
use std::time::Duration;

use tokio::time::sleep;

use crate::client::{Client, Error, full_status, open};
use crate::status::{Snapshot, TunnelDns};
use crate::wire;

/// How long a daemon that went away is left alone before it is asked for again.
const RETRY: Duration = Duration::from_secs(2);

/// A daemon as one of several on a machine, for whoever runs them side by side.
pub struct Instance {
    client: Client,
}

impl Instance {
    pub fn at(socket: impl Into<PathBuf>) -> Self {
        Self {
            client: open(socket.into()),
        }
    }

    /// Fixes what must differ between daemons sharing a machine, and turns off the
    /// daemon's own system DNS setup, which two daemons would overwrite for each other.
    pub async fn provision(
        &self,
        management_url: &str,
        interface: &str,
        wireguard_port: u16,
    ) -> Result<(), Error> {
        let request = wire::SetConfigRequest {
            management_url: management_url.to_owned(),
            interface_name: Some(interface.to_owned()),
            wireguard_port: Some(wireguard_port.into()),
            disable_dns: Some(true),
            ..Default::default()
        };
        self.client.clone().set_config(request).await?;
        Ok(())
    }

    /// Reports what the tunnel offers for DNS, to be set up in the daemon's stead:
    /// at once and then each time its status changes, with `None` while the tunnel
    /// is down or the daemon is away. Runs until dropped.
    pub async fn follow_dns<F>(&self, mut report: impl FnMut(Option<TunnelDns>) -> F)
    where
        F: Future<Output = ()>,
    {
        loop {
            if let Ok(stream) = self.client.clone().subscribe_status(full_status()).await {
                let mut stream = stream.into_inner();
                while let Ok(Some(reply)) = stream.message().await {
                    report(Snapshot::new(reply, Vec::new()).dns()).await;
                }
            }
            // The daemon is gone or restarting, and its resolver with it.
            report(None).await;
            sleep(RETRY).await;
        }
    }
}
