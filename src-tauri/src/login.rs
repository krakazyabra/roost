//! Roost at login: an agent of the user's, which launchd runs when the session
//! starts and which opens Roost in the menu bar alone.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// What Roost is opened with at login, so that it comes up without its window.
pub const QUIET: &str = "--at-login";

/// Where launchd looks for the agent, under the home directory.
const AGENT: &str = "Library/LaunchAgents/dev.roost.login.plist";

pub fn enabled() -> bool {
    agent().is_some_and(|agent| agent.exists())
}

/// Opens Roost at login from where it runs now, or no longer opens it.
pub fn set(on: bool) -> io::Result<()> {
    let agent = agent().ok_or_else(|| io::Error::other("There is no home directory"))?;
    if on {
        let program = env::current_exe()?;
        // The program is at `Roost.app/Contents/MacOS/roost`.
        let app = program
            .ancestors()
            .nth(3)
            .filter(|app| app.extension().is_some_and(|kind| kind == "app"))
            .ok_or_else(|| io::Error::other("Roost is not running from an app"))?;
        if let Some(agents) = agent.parent() {
            fs::create_dir_all(agents)?;
        }
        return fs::write(agent, plist(app));
    }
    match fs::remove_file(agent) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn agent() -> Option<PathBuf> {
    Some(PathBuf::from(env::var_os("HOME")?).join(AGENT))
}

/// The agent asks macOS to open the app, and so starts no second Roost next to
/// one that macOS has reopened by itself.
fn plist(app: &Path) -> String {
    let app = app
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>dev.roost.login</string>
	<key>ProgramArguments</key>
	<array>
		<string>/usr/bin/open</string>
		<string>-g</string>
		<string>-a</string>
		<string>{app}</string>
		<string>--args</string>
		<string>{QUIET}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::process::{Command, Stdio};

    use super::*;

    #[test]
    fn the_agent_is_a_plist_macos_accepts() {
        let mut lint = Command::new("/usr/bin/plutil")
            .args(["-lint", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let plist = plist(Path::new("/Applications/R&D <1>/Roost.app"));
        lint.stdin
            .take()
            .unwrap()
            .write_all(plist.as_bytes())
            .unwrap();
        assert!(lint.wait().unwrap().success());
    }
}
