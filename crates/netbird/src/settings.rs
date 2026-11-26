use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::client::Error;
use crate::daemon::Daemon;
use crate::wire;

/// The MTUs a daemon takes for its tunnel.
const MTU: RangeInclusive<u16> = 576..=8192;
/// What 32 bytes come to in base64, without the padding at the end.
const KEY_LENGTH: usize = 43;

/// The options of a daemon that are the user's to change.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    connect_on_start: bool,
    network_monitor: bool,
    client_routes: bool,
    server_routes: bool,
    ipv6: bool,
    mtu: u16,
    block_inbound: bool,
    block_lan_access: bool,
    quantum_resistance: bool,
    /// Peers without quantum resistance are let in all the same.
    quantum_permissive: bool,
    /// Whether a pre-shared key is set. A daemon does not give the key back,
    /// and [`Settings::save`] leaves it alone: [`Settings::pre_share`] replaces it.
    #[serde(skip_deserializing)]
    pre_shared_key: bool,
    ssh_server: bool,
    ssh_root: bool,
    ssh_sftp: bool,
    ssh_local_forwarding: bool,
    ssh_remote_forwarding: bool,
    /// Whoever opens a shell here signs in to the network first.
    ssh_sign_in: bool,
    /// The seconds a sign-in made for a shell on a peer is used again; at zero each shell asks anew.
    ssh_sign_in_kept: u32,
}

impl Settings {
    pub async fn of(daemon: &Daemon) -> Result<Self, Error> {
        let config = stored(daemon).await?;
        Ok(Self {
            connect_on_start: !config.disable_auto_connect,
            network_monitor: config.network_monitor,
            client_routes: !config.disable_client_routes,
            server_routes: !config.disable_server_routes,
            ipv6: !config.disable_ipv6,
            mtu: u16::try_from(config.mtu).unwrap_or_default(),
            block_inbound: config.block_inbound,
            block_lan_access: config.block_lan_access,
            quantum_resistance: config.rosenpass_enabled,
            quantum_permissive: config.rosenpass_permissive,
            pre_shared_key: !config.pre_shared_key.is_empty(),
            ssh_server: config.server_ssh_allowed,
            ssh_root: config.enable_ssh_root,
            ssh_sftp: config.enable_sshsftp,
            ssh_local_forwarding: config.enable_ssh_local_port_forwarding,
            ssh_remote_forwarding: config.enable_ssh_remote_port_forwarding,
            ssh_sign_in: !config.disable_ssh_auth,
            ssh_sign_in_kept: u32::try_from(config.ssh_jwt_cache_ttl).unwrap_or_default(),
        })
    }

    /// A connected daemon picks them up on its next connect. Some a daemon
    /// lets only root switch on, and answers anyone else [`Error::Reserved`].
    pub async fn save(&self, daemon: &Daemon) -> Result<(), Error> {
        if !MTU.contains(&self.mtu) {
            let (least, most) = (MTU.start(), MTU.end());
            return Err(Error::Refused(format!(
                "The MTU goes from {least} to {most}"
            )));
        }
        let change = wire::SetConfigRequest {
            disable_auto_connect: Some(!self.connect_on_start),
            network_monitor: Some(self.network_monitor),
            disable_client_routes: Some(!self.client_routes),
            disable_server_routes: Some(!self.server_routes),
            disable_ipv6: Some(!self.ipv6),
            mtu: Some(i64::from(self.mtu)),
            block_inbound: Some(self.block_inbound),
            block_lan_access: Some(self.block_lan_access),
            rosenpass_enabled: Some(self.quantum_resistance),
            rosenpass_permissive: Some(self.quantum_resistance && self.quantum_permissive),
            server_ssh_allowed: Some(self.ssh_server),
            enable_ssh_root: Some(self.ssh_root),
            enable_sshsftp: Some(self.ssh_sftp),
            enable_ssh_local_port_forwarding: Some(self.ssh_local_forwarding),
            enable_ssh_remote_port_forwarding: Some(self.ssh_remote_forwarding),
            disable_ssh_auth: Some(!self.ssh_sign_in),
            ssh_jwt_cache_ttl: Some(i32::try_from(self.ssh_sign_in_kept).unwrap_or(i32::MAX)),
            ..Default::default()
        };
        apply(daemon, change).await
    }

    /// Replaces the daemon's pre-shared key, or takes it away when `key` is empty.
    pub async fn pre_share(daemon: &Daemon, key: &str) -> Result<(), Error> {
        if !key.is_empty() && !is_key(key) {
            return Err(Error::Refused(
                "A pre-shared key is 32 bytes in base64, the way `wg genpsk` prints it".to_owned(),
            ));
        }
        let change = wire::SetConfigRequest {
            optional_pre_shared_key: Some(key.to_owned()),
            ..Default::default()
        };
        apply(daemon, change).await
    }
}

/// Changes what `change` names and leaves the rest of the daemon's config as it is.
async fn apply(daemon: &Daemon, change: wire::SetConfigRequest) -> Result<(), Error> {
    let request = wire::SetConfigRequest {
        // An empty URL would not mean "unchanged", so the request repeats the stored one.
        management_url: stored(daemon).await?.management_url,
        ..change
    };
    daemon.client().set_config(request).await?;
    Ok(())
}

async fn stored(daemon: &Daemon) -> Result<wire::GetConfigResponse, Error> {
    let request = wire::GetConfigRequest::default();
    Ok(daemon.client().get_config(request).await?.into_inner())
}

fn is_key(key: &str) -> bool {
    let letter = |byte: &u8| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/');
    matches!(key.as_bytes(), [body @ .., b'='] if body.len() == KEY_LENGTH && body.iter().all(letter))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_32_bytes_in_base64() {
        assert!(is_key("m3Pq0fT1aXv9c2Lw7yRk5ZsHd8NeJbGoUu4iAtQxV6E="));
        assert!(!is_key("m3Pq0fT1aXv9c2Lw7yRk5ZsHd8NeJbGoUu4iAtQxV6E"));
        assert!(!is_key("not a key"));
    }
}
