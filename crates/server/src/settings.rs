use crate::engines::Choice;
use boathouse_domain::PlaceKey;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What a person can set, in `settings.json`. Every field may be left out.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub port: u16,
    /// Names besides this machine's own that the server may be reached under, for example through a proxy on a private
    /// network.
    pub hosts: Vec<String>,
    /// How many daily backups to keep. 0 makes none.
    pub backups: usize,
    /// How many days of the request log to keep.
    pub log_days: usize,
    /// What to run in every new working copy of a place, such as `pnpm install`.
    pub setup: BTreeMap<PlaceKey, String>,
    /// Where a place's working copies go and what is in them, such as
    /// `{"/work/shop": {"folder": "/big/copies", "only": ["libs/shared"]}}`.
    pub copies: BTreeMap<PlaceKey, Copies>,
    /// How long the check of a Float plan's step may take, in minutes.
    pub check_minutes: u64,
    /// Which engine works as a dockmaster, as a skipper and as a checker, such as `{"skipper": "NAME"}`. The first
    /// engine that Boathouse has does the rest. An agent that has begun stays with its engine.
    pub engines: Choice,
    /// The same for single places, which goes before what is set for all.
    pub place_engines: BTreeMap<PlaceKey, Choice>,
    /// How many days a branch or worktree that an agent made stays after it was last used. 0 keeps them all.
    pub leftover_days: u32,
}

/// What is set about the working copies of one place, for its boats and its dockmasters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Copies {
    /// The folder they are made in. Without it they are with Boathouse's own files.
    pub folder: Option<PathBuf>,
    /// The only folders of the repository that a copy has, besides the place's own. Without it a copy has everything.
    pub only: Option<Vec<String>>,
}

impl Copies {
    fn wrong(&self) -> Option<String> {
        if let Some(folder) = self.folder.iter().find(|folder| !folder.is_absolute()) {
            let folder = folder.display();
            return Some(format!("\"{folder}\" has to be a full path, from / on"));
        }
        let plain = |path: &str| {
            let mut parts = path.trim_end_matches('/').split('/');
            !path.starts_with('-') && parts.all(|part| !matches!(part, "" | "." | ".."))
        };
        let bad = self.only.iter().flatten().find(|path| !plain(path))?;
        Some(format!(
            "\"{bad}\" has to be a folder by its path in the repository, such as \"libs/shared\""
        ))
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            port: 7430,
            hosts: Vec::new(),
            backups: 7,
            log_days: 7,
            setup: BTreeMap::new(),
            copies: BTreeMap::new(),
            check_minutes: 60,
            engines: Choice::default(),
            place_engines: BTreeMap::new(),
            leftover_days: 30,
        }
    }
}

impl Settings {
    pub fn read(path: &Path) -> Result<Self, String> {
        let wrong = |e: &dyn std::fmt::Display| format!("read {}: {e}", path.display());
        let raw = match std::fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(wrong(&e)),
        };
        let settings: Self = serde_json::from_str(&raw).map_err(|e| wrong(&e))?;
        if let Some(bad) = settings.hosts.iter().find(|h| !crate::hosts::is_name(h)) {
            return Err(wrong(&format!(
                "\"{bad}\" is not a host name: leave out the scheme, the port and the path"
            )));
        }
        if let Some(why) = settings.copies.values().find_map(Copies::wrong) {
            return Err(wrong(&format!("copies: {why}")));
        }
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::Copies;
    use std::path::PathBuf;

    #[test]
    fn a_folder_for_copies_is_named_in_full_and_the_ones_in_them_are_not() {
        let wrong = |folder: &str, only: &str| {
            let set = Copies {
                folder: Some(PathBuf::from(folder)),
                only: Some(vec![only.to_owned()]),
            };
            set.wrong().is_some()
        };
        assert!(!wrong("/big/copies", "libs/shared") && !wrong("/big", "libs/"));
        assert!(wrong("copies", "libs") && wrong("~/copies", "libs"));
        for only in ["", "/libs", "../libs", "libs/../..", "--stdin", "a//b"] {
            assert!(wrong("/big", only), "{only}");
        }
        assert!(Copies::default().wrong().is_none());
    }
}
