use boathouse_domain::PlaceKey;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which engine does what, by name. Whatever is left out is decided elsewhere.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EngineChoice {
    pub dockmaster: Option<String>,
    pub skipper: Option<String>,
    pub checker: Option<String>,
}

/// What is set about the working copies of one place, for its boats and its dockmasters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CopiesChoice {
    /// The folder they are made in. Without it they are with Boathouse's own files.
    pub folder: Option<String>,
    /// The only folders of the repository that a copy has, besides the place's own. Without it a copy has everything.
    pub only: Option<Vec<String>>,
}

/// What the person's file of settings says, with the usual value for what it leaves out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsResponse {
    /// Where the file is on the machine that Boathouse runs on.
    pub file: String,
    /// Names what the file held. A change says which one it was made from.
    pub version: String,
    /// Why the file cannot be read. The values here are then the last ones that could be, and nothing can be changed.
    pub problem: Option<String>,
    pub engines: EngineChoice,
    pub place_engines: BTreeMap<PlaceKey, EngineChoice>,
    pub copies: BTreeMap<PlaceKey, CopiesChoice>,
    pub check_minutes: u64,
    pub leftover_days: u32,
    pub backups: u32,
    pub log_days: u32,
    /// Changed only in the file, like the two after it.
    pub port: u16,
    pub hosts: Vec<String>,
    pub setup: BTreeMap<PlaceKey, String>,
    /// The names of what the file says and the running server does not do yet, because it reads that when it starts.
    pub waits_for_restart: Vec<String>,
}

/// Changes what is named here and leaves the rest of the file. A map replaces the one that was there.
///
/// What runs a command or could lock the person out has no field, so no browser can change it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditSettings {
    /// The version that the person looked at.
    pub version: String,
    #[serde(default)]
    pub engines: Option<EngineChoice>,
    #[serde(default)]
    pub place_engines: Option<BTreeMap<PlaceKey, EngineChoice>>,
    #[serde(default)]
    pub copies: Option<BTreeMap<PlaceKey, CopiesChoice>>,
    #[serde(default)]
    pub check_minutes: Option<u64>,
    #[serde(default)]
    pub leftover_days: Option<u32>,
    #[serde(default)]
    pub backups: Option<u32>,
    #[serde(default)]
    pub log_days: Option<u32>,
}

/// An engine that this Boathouse has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineState {
    pub name: String,
    pub version: Option<String>,
    /// Why it cannot work now, in words for the person who has to fix it.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnginesResponse {
    /// The first does whatever nobody set.
    pub engines: Vec<EngineState>,
}
