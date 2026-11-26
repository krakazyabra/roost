//! Client for one NetBird daemon.
//!
//! A daemon serves gRPC on a Unix socket; the NetBird CLI and tray app are
//! clients of the same API. This crate speaks it and turns the answers into
//! plain values, so nothing outside sees the wire types. [`Daemon`] is for
//! whoever uses a daemon, [`Instance`] for whoever runs several side by side.

mod client;
mod daemon;
mod instance;
mod settings;
mod status;

#[allow(dead_code, clippy::all, clippy::pedantic)]
mod wire {
    tonic::include_proto!("daemon");
}

pub use client::Error;
pub use daemon::Daemon;
pub use instance::Instance;
pub use settings::Settings;
pub use status::{Snapshot, State, TunnelDns};
