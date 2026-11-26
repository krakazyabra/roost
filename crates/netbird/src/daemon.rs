use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::Mutex;

use crate::client::{Client, Error, full_status, open};
use crate::status::{Network, Snapshot};
use crate::wire;

/// What a daemon answers when told to bring down a tunnel that is not up.
const NOT_UP: &str = "service is not up";

/// One NetBird daemon as its user reaches it, the way NetBird's own apps do.
#[derive(Clone)]
pub struct Daemon {
    client: Client,
    networks: Arc<Mutex<Option<Listing>>>,
}

/// The routed networks, kept with the revision the daemon gave them.
type Listing = (u64, Vec<Network>);

impl Daemon {
    pub fn at(socket: impl Into<PathBuf>) -> Self {
        Self {
            client: open(socket.into()),
            networks: Arc::default(),
        }
    }

    pub async fn status(&self) -> Result<Snapshot, Error> {
        let reply = self.client().status(full_status()).await?.into_inner();
        let revision = reply
            .full_status
            .as_ref()
            .map(|full| full.networks_revision);
        let mut known = self.networks.lock().await;
        match revision {
            Some(revision) if reply.status == "Connected" => {
                if known.as_ref().is_none_or(|(seen, _)| *seen != revision) {
                    // A failed listing leaves nothing cached, so the next status asks again.
                    *known = self.list_networks().await.ok().map(|list| (revision, list));
                }
            }
            _ => *known = None,
        }
        let networks = known
            .as_ref()
            .map(|(_, list)| list.clone())
            .unwrap_or_default();
        Ok(Snapshot::new(reply, networks))
    }

    /// Brings the tunnel up, signing in first if the network asks for it.
    ///
    /// When sign-in happens in the browser, `open` gets the page to show and the
    /// call waits until the user is done there. Dropping the future cancels it.
    pub async fn connect(
        &self,
        setup_key: Option<&str>,
        open: impl FnOnce(&str),
    ) -> Result<(), Error> {
        let mut client = self.client();
        let login = wire::LoginRequest {
            setup_key: setup_key.unwrap_or_default().to_owned(),
            is_unix_desktop_client: true,
            ..Default::default()
        };
        let login = client.login(login).await?.into_inner();
        if login.needs_sso_login {
            open(&login.verification_uri_complete);
            let wait = wire::WaitSsoLoginRequest {
                user_code: login.user_code,
                ..Default::default()
            };
            client.wait_sso_login(wait).await?;
        }
        let up = wire::UpRequest {
            r#async: true,
            ..Default::default()
        };
        client.up(up).await?;
        Ok(())
    }

    /// Brings the tunnel down and calls off a sign-in that is under way. A
    /// tunnel that is already down is left as it is.
    pub async fn disconnect(&self) -> Result<(), Error> {
        match self.client().down(wire::DownRequest {}).await {
            Err(status) if status.message() == NOT_UP => Ok(()),
            reply => Ok(reply.map(drop)?),
        }
    }

    /// Forgets the sign-in and removes this machine from the network.
    pub async fn sign_out(&self) -> Result<(), Error> {
        self.client().logout(wire::LogoutRequest::default()).await?;
        Ok(())
    }

    /// Starts or stops using one routed network.
    pub async fn route(&self, network: &str, selected: bool) -> Result<(), Error> {
        let mut client = self.client();
        let request = wire::SelectNetworksRequest {
            network_i_ds: vec![network.to_owned()],
            append: true,
            all: false,
        };
        if selected {
            client.select_networks(request).await?;
        } else {
            client.deselect_networks(request).await?;
        }
        Ok(())
    }

    pub(crate) fn client(&self) -> Client {
        self.client.clone()
    }

    async fn list_networks(&self) -> Result<Vec<Network>, Error> {
        let reply = self
            .client()
            .list_networks(wire::ListNetworksRequest {})
            .await?;
        Ok(reply
            .into_inner()
            .routes
            .into_iter()
            .map(Network::from)
            .collect())
    }
}
