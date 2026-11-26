//! Jobs launchd runs as root and restarts when they exit.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{fs, io, thread};

/// launchd loads what is here at every boot.
const AT_BOOT: &str = "/Library/LaunchDaemons";
/// launchd does not look here on its own.
const UNTIL_BOOT: &str = "/var/run";
/// launchd kills a job that has not exited 20 seconds after it was told to stop.
const EXIT: Duration = Duration::from_secs(25);

pub struct Job {
    pub label: String,
    pub arguments: Vec<String>,
    pub environment: Vec<(&'static str, String)>,
    /// Where the program's stdout and stderr go.
    pub output: PathBuf,
    /// Comes back at every boot. A job that does not is gone at the next one.
    pub at_boot: bool,
}

impl Job {
    /// Registers the job and starts it, replacing a running one with the same label.
    pub fn start(&self) -> io::Result<()> {
        let file = file(&self.label, self.at_boot);
        fs::write(&file, self.plist())?;
        let _ = launchctl(&["bootout", &target(&self.label)]);
        await_exit(&self.label);
        launchctl(&["bootstrap", "system", &file.to_string_lossy()])
    }

    fn plist(&self) -> String {
        let arguments: String = self
            .arguments
            .iter()
            .map(|argument| string(argument, 2))
            .collect();
        let environment: String = self
            .environment
            .iter()
            .map(|(name, value)| format!("\t\t<key>{}</key>\n{}", escape(name), string(value, 2)))
            .collect();
        let output = string(&self.output.to_string_lossy(), 1);
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
{label}	<key>ProgramArguments</key>
	<array>
{arguments}	</array>
	<key>EnvironmentVariables</key>
	<dict>
{environment}	</dict>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<true/>
	<key>StandardOutPath</key>
{output}	<key>StandardErrorPath</key>
{output}</dict>
</plist>
"#,
            label = string(&self.label, 1),
        )
    }
}

/// Waits for a job that was told to stop to be gone. Until then launchd answers
/// "Input/output error" to a new job under its label, and a daemon with a tunnel
/// up takes seconds to go.
fn await_exit(label: &str) {
    let mut waited = Duration::ZERO;
    while waited < EXIT && launchctl(&["print", &target(label)]).is_ok() {
        thread::sleep(Duration::from_millis(100));
        waited += Duration::from_millis(100);
    }
}

/// Stops the job and forgets it. Not an error if it never existed.
pub fn stop(label: &str) {
    let _ = launchctl(&["bootout", &target(label)]);
    // Whichever kind it was: before 0.1.2 Roost had every job come back at boot.
    for at_boot in [true, false] {
        let _ = fs::remove_file(file(label, at_boot));
    }
}

fn file(label: &str, at_boot: bool) -> PathBuf {
    let dir = if at_boot { AT_BOOT } else { UNTIL_BOOT };
    Path::new(dir).join(format!("{label}.plist"))
}

fn target(label: &str) -> String {
    format!("system/{label}")
}

fn launchctl(arguments: &[&str]) -> io::Result<()> {
    let run = Command::new("/bin/launchctl").args(arguments).output()?;
    if run.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&run.stderr);
    Err(io::Error::other(format!(
        "launchctl {}: {}",
        arguments[0],
        said.trim()
    )))
}

fn string(value: &str, depth: usize) -> String {
    format!("{}<string>{}</string>\n", "\t".repeat(depth), escape(value))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg_attr(not(target_os = "macos"), ignore = "plutil comes with macOS")]
    fn the_plist_is_one_macos_accepts() {
        let job = Job {
            label: "dev.roost.test".to_owned(),
            arguments: vec!["/bin/echo".to_owned(), "a & <b>".to_owned()],
            environment: vec![("NB_STATE_DIR", "/var/lib/roost/1".to_owned())],
            output: PathBuf::from("/var/log/roost/1.out.log"),
            at_boot: false,
        };
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("job.plist");
        fs::write(&file, job.plist()).unwrap();

        let read = |key: &str| {
            let run = Command::new("/usr/bin/plutil")
                .args(["-extract", key, "raw", "-o", "-"])
                .arg(&file)
                .output()
                .unwrap();
            assert!(
                run.status.success(),
                "{}",
                String::from_utf8_lossy(&run.stdout)
            );
            String::from_utf8(run.stdout).unwrap().trim().to_owned()
        };
        assert_eq!(read("ProgramArguments.1"), "a & <b>");
        assert_eq!(
            read("EnvironmentVariables.NB_STATE_DIR"),
            "/var/lib/roost/1"
        );
        assert_eq!(read("KeepAlive"), "true");
    }

    #[test]
    fn only_a_job_meant_for_boot_is_where_launchd_looks_then() {
        assert!(file("dev.roost.test", true).starts_with("/Library/LaunchDaemons"));
        assert!(!file("dev.roost.test", false).starts_with("/Library"));
    }
}
