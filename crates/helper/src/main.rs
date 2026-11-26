mod install;
mod launchd;
mod registry;
mod resolver;
mod serve;
mod supervisor;

use std::process::ExitCode;

fn main() -> ExitCode {
    let done = match std::env::args().nth(1).as_deref() {
        Some("serve") => serve::run(),
        Some("install") => install::install(),
        Some("uninstall") => install::uninstall(),
        _ => {
            eprintln!("usage: roost-helper serve | install | uninstall");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("roost-helper: {error}");
            ExitCode::FAILURE
        }
    }
}
