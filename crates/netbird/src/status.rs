use std::net::Ipv4Addr;

use serde::Serialize;

use crate::wire;

/// Where a daemon is between signed out and connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Idle,
    Connecting,
    Connected,
    NeedsLogin,
    LoginFailed,
    SessionExpired,
}

impl State {
    fn parse(status: &str) -> Self {
        match status {
            "Connecting" => Self::Connecting,
            "Connected" => Self::Connected,
            "NeedsLogin" => Self::NeedsLogin,
            "LoginFailed" => Self::LoginFailed,
            "SessionExpired" => Self::SessionExpired,
            _ => Self::Idle,
        }
    }
}

/// Everything a daemon reports about its tunnel at one moment.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    state: State,
    daemon_version: String,
    /// Unix seconds; absent when the sign-in does not expire.
    session_expires_at: Option<i64>,
    management: Link,
    signal: Link,
    /// This machine's address in the network, with the prefix length.
    address: String,
    address6: String,
    fqdn: String,
    peers: Vec<Peer>,
    relays: Vec<Relay>,
    nameservers: Vec<Nameservers>,
    networks: Vec<Network>,
}

/// The resolver a daemon runs inside its tunnel and the domains to ask it about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TunnelDns {
    pub resolver: Ipv4Addr,
    pub domains: Vec<String>,
}

impl Snapshot {
    pub(crate) fn new(reply: wire::StatusResponse, networks: Vec<Network>) -> Self {
        let full = reply.full_status.unwrap_or_default();
        let local = full.local_peer_state.unwrap_or_default();
        Self {
            state: State::parse(&reply.status),
            daemon_version: reply.daemon_version,
            session_expires_at: reply.session_expires_at.and_then(unix_seconds),
            management: full.management_state.map(Link::from).unwrap_or_default(),
            signal: full.signal_state.map(Link::from).unwrap_or_default(),
            address: local.ip,
            address6: local.ipv6,
            fqdn: local.fqdn,
            peers: full.peers.into_iter().map(Peer::from).collect(),
            relays: full.relays.into_iter().map(Relay::from).collect(),
            nameservers: full
                .dns_servers
                .into_iter()
                .map(Nameservers::from)
                .collect(),
            networks,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// `None` while the tunnel is down: nothing answers at the resolver then.
    pub(crate) fn dns(&self) -> Option<TunnelDns> {
        if self.state != State::Connected {
            return None;
        }
        let resolver = resolver_address(&self.address)?;
        // The daemon goes on answering for a group it could not reach when it last looked,
        // so the domains are the network's whatever `enabled` says.
        let served = self
            .nameservers
            .iter()
            .flat_map(|group| &group.domains)
            .map(String::as_str);
        // Peers are named under the rest of this machine's own name.
        let peers = self.fqdn.split_once('.').map(|(_, zone)| zone);
        let mut domains: Vec<String> = served
            .chain(peers)
            .map(|domain| domain.trim_matches('.').to_ascii_lowercase())
            .filter(|domain| !domain.is_empty())
            .collect();
        domains.sort();
        domains.dedup();
        Some(TunnelDns { resolver, domains })
    }
}

/// The daemon answers DNS at the last host address of its network.
fn resolver_address(address: &str) -> Option<Ipv4Addr> {
    let (ip, prefix) = address.split_once('/')?;
    let ip: Ipv4Addr = ip.parse().ok()?;
    let prefix: u32 = prefix.parse().ok().filter(|bits| *bits <= 30)?;
    let broadcast = u32::from(ip) | (u32::MAX >> prefix);
    Some(Ipv4Addr::from(broadcast - 1))
}

/// The connection to one of the network's servers.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
struct Link {
    url: String,
    connected: bool,
    error: String,
}

impl From<wire::ManagementState> for Link {
    fn from(state: wire::ManagementState) -> Self {
        Self {
            url: state.url,
            connected: state.connected,
            error: state.error,
        }
    }
}

impl From<wire::SignalState> for Link {
    fn from(state: wire::SignalState) -> Self {
        Self {
            url: state.url,
            connected: state.connected,
            error: state.error,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Peer {
    fqdn: String,
    address: String,
    address6: String,
    public_key: String,
    /// `Connected`, `Connecting` or `Idle`, as the daemon names them.
    status: String,
    status_since: Option<i64>,
    relayed: bool,
    relay: String,
    local_candidate: String,
    local_endpoint: String,
    remote_candidate: String,
    remote_endpoint: String,
    last_handshake: Option<i64>,
    received: i64,
    sent: i64,
    latency_ms: Option<f64>,
    quantum_resistant: bool,
    /// The routed networks reachable through this peer.
    networks: Vec<String>,
}

impl From<wire::PeerState> for Peer {
    fn from(peer: wire::PeerState) -> Self {
        Self {
            fqdn: peer.fqdn,
            address: peer.ip,
            address6: peer.ipv6,
            public_key: peer.pub_key,
            status: peer.conn_status,
            status_since: peer.conn_status_update.and_then(unix_seconds),
            relayed: peer.relayed,
            relay: peer.relay_address,
            local_candidate: peer.local_ice_candidate_type,
            local_endpoint: peer.local_ice_candidate_endpoint,
            remote_candidate: peer.remote_ice_candidate_type,
            remote_endpoint: peer.remote_ice_candidate_endpoint,
            last_handshake: peer.last_wireguard_handshake.and_then(unix_seconds),
            received: peer.bytes_rx,
            sent: peer.bytes_tx,
            latency_ms: peer.latency.and_then(milliseconds),
            quantum_resistant: peer.rosenpass_enabled,
            networks: peer.networks,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Relay {
    uri: String,
    available: bool,
    error: String,
    transport: String,
}

impl From<wire::RelayState> for Relay {
    fn from(relay: wire::RelayState) -> Self {
        Self {
            uri: relay.uri,
            available: relay.available,
            error: relay.error,
            transport: relay.transport,
        }
    }
}

/// A group of upstream DNS servers and the domains the network sends to them.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct Nameservers {
    servers: Vec<String>,
    domains: Vec<String>,
    enabled: bool,
    error: String,
}

impl From<wire::NsGroupState> for Nameservers {
    fn from(group: wire::NsGroupState) -> Self {
        Self {
            servers: group.servers,
            domains: group.domains,
            enabled: group.enabled,
            error: group.error,
        }
    }
}

/// A subnet or a set of domains the network can route through one of its peers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Network {
    id: String,
    range: String,
    domains: Vec<String>,
    selected: bool,
}

impl From<wire::Network> for Network {
    fn from(network: wire::Network) -> Self {
        Self {
            id: network.id,
            range: network.range,
            domains: network.domains,
            selected: network.selected,
        }
    }
}

/// The daemon sends the zero time for "never"; that and anything before 1970 is absent here.
fn unix_seconds(time: prost_types::Timestamp) -> Option<i64> {
    (time.seconds > 0).then_some(time.seconds)
}

fn milliseconds(duration: prost_types::Duration) -> Option<f64> {
    let nanos = duration.seconds as f64 * 1e9 + f64::from(duration.nanos);
    (nanos > 0.0).then_some(nanos / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolver_is_the_last_host_address() {
        assert_eq!(
            resolver_address("100.64.240.71/16"),
            Some(Ipv4Addr::new(100, 64, 255, 254))
        );
        assert_eq!(
            resolver_address("100.111.3.9/24"),
            Some(Ipv4Addr::new(100, 111, 3, 254))
        );
        assert_eq!(resolver_address("100.64.240.71"), None);
    }

    #[test]
    fn a_nameserver_out_of_reach_keeps_its_domains() {
        let reply = wire::StatusResponse {
            status: "Connected".to_owned(),
            full_status: Some(wire::FullStatus {
                local_peer_state: Some(wire::LocalPeerState {
                    ip: "100.64.240.71/16".to_owned(),
                    fqdn: "laptop.peers.example".to_owned(),
                    ..Default::default()
                }),
                dns_servers: vec![wire::NsGroupState {
                    servers: vec!["10.0.0.2:53".to_owned()],
                    domains: vec!["corp.example".to_owned()],
                    enabled: false,
                    error: String::new(),
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            Snapshot::new(reply, Vec::new())
                .dns()
                .map(|dns| dns.domains),
            Some(vec!["corp.example".to_owned(), "peers.example".to_owned()])
        );
    }
}
