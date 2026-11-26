//! The connections that exist, kept in a file so they outlive the helper.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const STATE: &str = "/var/lib/roost";
pub const LOGS: &str = "/var/log/roost";

/// Interfaces are named `utun110` to `utun209`, clear of the `utun100` a stock NetBird uses.
const FIRST_INTERFACE: u16 = 110;
/// A stock NetBird listens on 51820.
const FIRST_PORT: u16 = 51830;
const SLOTS: u16 = 99;

/// A connection as the user made it. Its slot is its identity: the daemon's
/// interface, port, socket and directories all follow from the number.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    slot: u16,
    name: String,
    management_url: String,
    /// The user's own domains, as given to `set_domains`.
    domains: Vec<String>,
}

impl Record {
    pub fn slot(&self) -> u16 {
        self.slot
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn management_url(&self) -> &str {
        &self.management_url
    }

    pub fn domains(&self) -> &[String] {
        &self.domains
    }

    pub fn label(&self) -> String {
        format!("dev.roost.connection.{}", self.slot)
    }

    pub fn interface(&self) -> String {
        format!("utun{}", FIRST_INTERFACE + self.slot)
    }

    pub fn wireguard_port(&self) -> u16 {
        FIRST_PORT + self.slot
    }

    /// The flag the daemon tags its routes with, to tell them from another daemon's
    /// when it cleans up. Two can be handed out: macOS marks routes with the third
    /// for its own expiry, and deletes whatever carries it. A stock NetBird uses
    /// the first, so the second goes out before it.
    pub fn route_flag(&self) -> u8 {
        if self.slot % 2 == 1 { 2 } else { 1 }
    }

    pub fn socket(&self) -> PathBuf {
        PathBuf::from(format!("/var/run/roost-{}.sock", self.slot))
    }

    /// Holds the daemon's keys and sign-in.
    pub fn state_dir(&self) -> PathBuf {
        Path::new(STATE).join(self.slot.to_string())
    }

    pub fn log(&self) -> PathBuf {
        Path::new(LOGS).join(format!("{}.log", self.slot))
    }

    /// What launchd captures from the daemon outside its own log.
    pub fn output(&self) -> PathBuf {
        Path::new(LOGS).join(format!("{}.out.log", self.slot))
    }
}

pub struct Registry {
    file: PathBuf,
    records: Vec<Record>,
}

impl Registry {
    pub fn load(file: PathBuf) -> io::Result<Self> {
        let records = match fs::read(&file) {
            Ok(json) => serde_json::from_slice(&json)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        Ok(Self { file, records })
    }

    pub fn iter(&self) -> impl Iterator<Item = &Record> {
        self.records.iter()
    }

    /// Gives the new connection the lowest free slot. Names are told apart
    /// without regard to case, and two connections cannot share one.
    pub fn add(&mut self, name: &str, management_url: &str) -> io::Result<Record> {
        if self
            .records
            .iter()
            .any(|record| record.name.eq_ignore_ascii_case(name))
        {
            return Err(io::Error::other(format!(
                "There already is a connection named {name}"
            )));
        }
        let slot = (1..=SLOTS)
            .find(|slot| self.records.iter().all(|record| record.slot != *slot))
            .ok_or_else(|| io::Error::other("There is no room for another connection"))?;
        let record = Record {
            slot,
            name: name.to_owned(),
            management_url: management_url.to_owned(),
            domains: Vec::new(),
        };
        self.records.push(record.clone());
        self.records.sort_by_key(|record| record.slot);
        self.save()?;
        Ok(record)
    }

    pub fn remove(&mut self, slot: u16) -> io::Result<Option<Record>> {
        let Some(at) = self.records.iter().position(|record| record.slot == slot) else {
            return Ok(None);
        };
        let record = self.records.remove(at);
        self.save()?;
        Ok(Some(record))
    }

    /// False when there is no such connection.
    pub fn set_domains(&mut self, slot: u16, domains: Vec<String>) -> io::Result<bool> {
        let Some(record) = self.records.iter_mut().find(|record| record.slot == slot) else {
            return Ok(false);
        };
        record.domains = domains;
        self.save()?;
        Ok(true)
    }

    fn save(&self) -> io::Result<()> {
        // Replaced in one step, so a crash cannot leave half a file.
        let staged = self.file.with_extension("new");
        fs::write(&staged, serde_json::to_vec_pretty(&self.records)?)?;
        fs::rename(staged, &self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_freed_slot_is_reused_and_survives_a_reload() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("connections.json");
        let mut registry = Registry::load(file.clone()).unwrap();
        for name in ["a", "b", "c"] {
            registry.add(name, "https://example.com").unwrap();
        }
        registry.remove(2).unwrap();
        assert!(registry.add("A", "https://example.com").is_err());
        let again = registry.add("d", "https://example.com").unwrap();
        assert_eq!(
            (
                again.slot(),
                again.interface().as_str(),
                again.wireguard_port()
            ),
            (2, "utun112", 51832)
        );

        let slots: Vec<u16> = Registry::load(file)
            .unwrap()
            .iter()
            .map(Record::slot)
            .collect();
        assert_eq!(slots, [1, 2, 3]);
    }
}
