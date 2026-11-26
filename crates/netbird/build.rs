fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto = "../../proto/netbird/daemon.proto";
    println!("cargo:rerun-if-changed={proto}");
    // protox parses the schema itself, so building needs no `protoc` on the machine.
    let descriptors = protox::compile([proto], ["../../proto/netbird"])?;
    tonic_prost_build::configure()
        .build_server(false)
        .compile_fds(descriptors)?;
    Ok(())
}
