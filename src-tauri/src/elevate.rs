//! Runs a program that ships inside the app as root, once macOS has asked the
//! user for an administrator's password. The program is the helper, to install
//! or remove it, or Roost itself on an errand: saving settings that a daemon
//! lets only root switch on.

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, ExitCode};

use roost_netbird::{Daemon, Settings};
use tokio::task::spawn_blocking;

/// AppleScript's own password prompt. Every word of the command is quoted
/// there, so nothing in it is read as shell.
const SCRIPT: [&str; 7] = [
    "on run argv",
    "set command to \"\"",
    "repeat with part in rest of argv",
    "set command to command & quoted form of (contents of part) & space",
    "end repeat",
    "do shell script command with prompt (item 1 of argv) with administrator privileges",
    "end run",
];
/// How AppleScript reports that the user backed out of the prompt.
const CANCELLED: &str = "(-128)";
/// What Roost is started with when it is on an errand.
const ERRAND: &str = "save-settings";

/// Runs `roost-helper <subcommand>` as root. False when the user backed out.
pub async fn helper(subcommand: &'static str, prompt: &'static str) -> Result<bool, String> {
    let helper = env::current_exe()
        .map_err(|error| error.to_string())?
        .with_file_name("roost-helper");
    as_root(prompt, vec![helper.into(), subcommand.into()]).await
}

/// Saves a daemon's settings as root. False when the user backed out.
pub async fn settings(socket: &Path, settings: &Settings) -> Result<bool, String> {
    let roost = env::current_exe().map_err(|error| error.to_string())?;
    let settings = serde_json::to_string(settings).map_err(|error| error.to_string())?;
    let command = vec![roost.into(), ERRAND.into(), socket.into(), settings.into()];
    as_root(
        "Roost wants to change a setting that takes an administrator.",
        command,
    )
    .await
}

/// Does the errand Roost was started for, if it was started for one and not to show its window.
pub fn errand(mut arguments: impl Iterator<Item = String>) -> Option<ExitCode> {
    if arguments.nth(1)? != ERRAND {
        return None;
    }
    let saved = match (arguments.next(), arguments.next()) {
        (Some(socket), Some(settings)) => save(&socket, &settings),
        _ => Err("A socket and the settings to save there are missing".to_owned()),
    };
    Some(match saved {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    })
}

fn save(socket: &str, settings: &str) -> Result<(), String> {
    let settings: Settings = serde_json::from_str(settings).map_err(|error| error.to_string())?;
    // A daemon's channel is opened from inside the runtime that will drive it.
    tauri::async_runtime::block_on(async { settings.save(&Daemon::at(socket)).await })
        .map_err(|error| error.to_string())
}

async fn as_root(prompt: &'static str, command: Vec<OsString>) -> Result<bool, String> {
    let run = move || {
        Command::new("/usr/bin/osascript")
            .args(SCRIPT.iter().flat_map(|line| ["-e", line]))
            .arg(prompt)
            .args(command)
            .output()
    };
    let output = spawn_blocking(run)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(true);
    }
    let complaint = String::from_utf8_lossy(&output.stderr);
    if complaint.contains(CANCELLED) {
        return Ok(false);
    }
    Err(reason(&complaint).to_owned())
}

/// The program's own words out of `0:123: execution error: roost-helper: … (1)`.
fn reason(complaint: &str) -> &str {
    let said = complaint
        .split_once("execution error: ")
        .map_or(complaint, |(_, said)| said)
        .trim();
    let said = said.rsplit_once(" (").map_or(said, |(said, _)| said);
    said.strip_prefix("roost-helper: ").unwrap_or(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_is_what_the_helper_said() {
        let complaint =
            "0:142: execution error: roost-helper: Operation not permitted (os error 1) (1)\n";
        assert_eq!(reason(complaint), "Operation not permitted (os error 1)");
    }
}
