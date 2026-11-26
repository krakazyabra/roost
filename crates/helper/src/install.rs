//! Putting the helper where launchd runs it from, and taking everything back out.

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::{env, io};

use roost_helper::SOCKET;

use crate::launchd::{self, Job};
use crate::registry::{LOGS, STATE};
use crate::supervisor;

const LABEL: &str = "dev.roost.helper";
const HOME: &str = "/Library/PrivilegedHelperTools";
const BINARY: &str = "/Library/PrivilegedHelperTools/dev.roost.helper";

/// Copies this binary into place and has launchd run it. Run again from a newer
/// build, it replaces the helper, and the connections restart once the app is
/// back with the new one.
pub fn install() -> io::Result<()> {
    for dir in [HOME, STATE, LOGS] {
        fs::create_dir_all(dir)?;
    }
    // Written as a new file rather than copied, so the quarantine mark of a
    // downloaded app does not come along. Swapped in whole, as the old helper may be running.
    let staged = format!("{BINARY}.new");
    fs::write(&staged, fs::read(env::current_exe()?)?)?;
    fs::set_permissions(&staged, Permissions::from_mode(0o755))?;
    fs::rename(&staged, BINARY)?;

    let job = Job {
        label: LABEL.to_owned(),
        arguments: vec![BINARY.to_owned(), "serve".to_owned()],
        environment: Vec::new(),
        output: PathBuf::from(LOGS).join("helper.log"),
        at_boot: true,
    };
    job.start()
}

/// Stops the helper and every connection, and deletes what they kept.
pub fn uninstall() -> io::Result<()> {
    launchd::stop(LABEL);
    supervisor::disband()?;
    for dir in [STATE, LOGS] {
        let _ = fs::remove_dir_all(dir);
    }
    for file in [SOCKET, BINARY] {
        let _ = fs::remove_file(file);
    }
    Ok(())
}
