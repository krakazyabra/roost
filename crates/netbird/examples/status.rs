//! Prints what a daemon reports: `cargo run --example status -- /var/run/netbird.sock`

use roost_netbird::Daemon;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let socket = std::env::args().nth(1).ok_or("usage: status <socket>")?;
    let snapshot = Daemon::at(socket).status().await?;
    println!("{}", serde_json::to_string_pretty(&snapshot)?);
    Ok(())
}
