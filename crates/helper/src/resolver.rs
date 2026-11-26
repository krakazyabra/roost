//! The files in `/etc/resolver` that send a domain's lookups into a tunnel.
//!
//! macOS reads one file per domain from that directory and asks the nameserver
//! written in it about names under the domain, and nobody else. Each file made
//! here says so in its first line, and files without that line are never touched.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::path::Path;
use std::process::Command;
use std::{fs, io};

pub const DIR: &str = "/etc/resolver";

const MARK: &str = "# Roost connection ";

/// The domains a connection wants and the resolver inside its tunnel.
pub struct Claim {
    pub slot: u16,
    pub resolver: Ipv4Addr,
    pub domains: Vec<String>,
}

/// What `/etc/resolver` serves after a [`sync`].
pub struct Served {
    /// Each domain with the connection that got it.
    pub domains: Vec<(u16, String)>,
    /// Whether any file was written or removed.
    pub changed: bool,
}

/// Makes the directory match the claims: writes what is missing, removes what no
/// claim asks for any more. A domain two connections claim stays with the one
/// that has it, and otherwise goes to the lower slot.
pub fn sync(dir: &Path, claims: &[Claim]) -> io::Result<Served> {
    let present = present(dir)?;
    let mut wanted: BTreeMap<&str, &Claim> = BTreeMap::new();
    for claim in claims {
        for domain in claim.domains.iter().filter(|domain| is_domain(domain)) {
            match present.get(domain.as_str()) {
                Some(Owner::Other) => {}
                Some(Owner::Connection(slot)) if *slot == claim.slot => {
                    wanted.insert(domain, claim);
                }
                _ => {
                    wanted.entry(domain).or_insert(claim);
                }
            }
        }
    }

    let mut changed = false;
    for (domain, owner) in &present {
        if matches!(owner, Owner::Connection(_)) && !wanted.contains_key(domain.as_str()) {
            fs::remove_file(dir.join(domain))?;
            changed = true;
        }
    }
    for (domain, claim) in &wanted {
        let file = dir.join(domain);
        let text = format!("{MARK}{}\nnameserver {}\n", claim.slot, claim.resolver);
        if fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            fs::create_dir_all(dir)?;
            fs::write(&file, text)?;
            changed = true;
        }
    }
    let domains = wanted
        .into_iter()
        .map(|(domain, claim)| (claim.slot, domain.to_owned()))
        .collect();
    Ok(Served { domains, changed })
}

/// Drops the answers macOS remembers, so a changed resolver is asked at once.
pub fn forget_cached_answers() {
    let _ = Command::new("/usr/bin/dscacheutil")
        .arg("-flushcache")
        .status();
    let _ = Command::new("/usr/bin/killall")
        .args(["-HUP", "mDNSResponder"])
        .status();
}

/// Whether the name is safe to use as a file name here and means something to DNS.
pub fn is_domain(name: &str) -> bool {
    let label = |label: &str| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
    };
    name.len() <= 253 && name.split('.').all(label)
}

enum Owner {
    Connection(u16),
    /// A file someone else put there.
    Other,
}

fn present(dir: &Path) -> io::Result<BTreeMap<String, Owner>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error),
    };
    let mut present = BTreeMap::new();
    for entry in entries {
        let entry = entry?;
        let Ok(domain) = entry.file_name().into_string() else {
            continue;
        };
        let text = fs::read_to_string(entry.path()).unwrap_or_default();
        let owner = match text.lines().next().and_then(|line| line.strip_prefix(MARK)) {
            // An unreadable number is still a file of ours; slot 0 is nobody's, so it goes.
            Some(slot) => Owner::Connection(slot.parse().unwrap_or(0)),
            None => Owner::Other,
        };
        present.insert(domain, owner);
    }
    Ok(present)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(slot: u16, last: u8, domains: &[&str]) -> Claim {
        Claim {
            slot,
            resolver: Ipv4Addr::new(100, 64, 255, last),
            domains: domains.iter().map(|domain| (*domain).to_owned()).collect(),
        }
    }

    #[test]
    fn follows_the_claims_and_leaves_foreign_files_alone() {
        let dir = tempfile::tempdir().unwrap();
        let read = |domain: &str| fs::read_to_string(dir.path().join(domain)).ok();
        fs::write(dir.path().join("corp.example"), "nameserver 10.0.0.1\n").unwrap();

        let both = [
            claim(2, 2, &["shared.example", "two.example", "../etc/passwd"]),
            claim(1, 1, &["shared.example", "corp.example"]),
        ];
        let served = sync(dir.path(), &both[..1]).unwrap();
        assert!(served.changed);
        assert_eq!(
            read("shared.example").unwrap(),
            "# Roost connection 2\nnameserver 100.64.255.2\n"
        );

        // Connection 1 arrives later: the shared domain stays where it is, the foreign file is not ours to take.
        let served = sync(dir.path(), &both).unwrap();
        assert_eq!(
            served.domains,
            [
                (2, "shared.example".to_owned()),
                (2, "two.example".to_owned())
            ]
        );
        assert!(!served.changed);
        assert_eq!(read("corp.example").unwrap(), "nameserver 10.0.0.1\n");

        // Connection 2 goes down: its own domain disappears and the shared one moves over.
        let served = sync(dir.path(), &both[1..]).unwrap();
        assert_eq!(served.domains, [(1, "shared.example".to_owned())]);
        assert_eq!(read("two.example"), None);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}
