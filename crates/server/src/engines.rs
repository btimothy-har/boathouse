//! The engines that this Boathouse has, and which of them does what.

use crate::Settings;
use boathouse_domain::{PlaceKey, printable_line};
use boathouse_engine::Engine;
use serde::Deserialize;
use std::sync::Arc;

/// Makes an engine, given the environment that the person's login shell sets up.
pub type MakeEngine = Box<dyn Fn(&[(String, String)]) -> Arc<dyn Engine> + Send + Sync>;

/// Every engine in this program, by the name that settings call it. There is always one, which does everything that
/// nobody set.
pub struct Engines {
    first: (&'static str, MakeEngine),
    more: Vec<(&'static str, MakeEngine)>,
}

impl Engines {
    pub fn new(name: &'static str, make: MakeEngine) -> Self {
        Self {
            first: (name, make),
            more: Vec::new(),
        }
    }

    #[must_use]
    pub fn and(mut self, name: &'static str, make: MakeEngine) -> Self {
        self.more.push((name, make));
        self
    }

    pub fn first(&self) -> &'static str {
        self.first.0
    }

    /// The error is for the person, who may have written the name.
    pub fn make(&self, name: &str, env: &[(String, String)]) -> Result<Arc<dyn Engine>, String> {
        let all = || std::iter::once(&self.first).chain(&self.more);
        if let Some((_, make)) = all().find(|(known, _)| *known == name) {
            return Ok(make(env));
        }
        let known: Vec<&str> = all().map(|(known, _)| *known).collect();
        Err(format!(
            "this Boathouse has no engine called \"{}\", only {}. Look at \"engines\" in settings.json, and restart \
             Boathouse after a change",
            printable_line(name),
            known.join(" and ")
        ))
    }
}

/// What an engine is wanted for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Dockmaster,
    Skipper,
    Checker,
}

impl Work {
    pub const ALL: [Self; 3] = [Self::Dockmaster, Self::Skipper, Self::Checker];
}

/// Which engine does what, by name. Whatever is left out is decided elsewhere.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub dockmaster: Option<String>,
    pub skipper: Option<String>,
    pub checker: Option<String>,
}

impl Choice {
    fn of(&self, work: Work) -> Option<&str> {
        match work {
            Work::Dockmaster => &self.dockmaster,
            Work::Skipper => &self.skipper,
            Work::Checker => &self.checker,
        }
        .as_deref()
    }
}

impl Settings {
    /// What is set for the place counts before what is set for all of them.
    pub fn engine_for(&self, place: &PlaceKey, work: Work) -> Option<&str> {
        let here = self.place_engines.get(place).and_then(|here| here.of(work));
        here.or_else(|| self.engines.of(work))
    }

    /// The engines that agents may need, each once.
    pub fn engines_in_use<'a>(&'a self, first: &'a str) -> Vec<&'a str> {
        let mut all: Vec<&str> = Vec::new();
        let usual = |work| self.engines.of(work).unwrap_or(first);
        all.extend(Work::ALL.map(usual));
        let here = self.place_engines.values();
        all.extend(here.flat_map(|here| Work::ALL.into_iter().filter_map(|work| here.of(work))));
        all.sort_unstable();
        all.dedup();
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(text: &str) -> Settings {
        serde_json::from_str(text).expect("settings")
    }

    fn key(raw: &str) -> PlaceKey {
        PlaceKey::parse(raw).expect("a place")
    }

    #[test]
    fn a_place_goes_before_the_role_and_the_role_before_nothing() {
        let set = settings(
            r#"{"engines": {"skipper": "two", "checker": "three"},
                "place_engines": {"/work/a": {"skipper": "four"}}}"#,
        );
        let all = |place: &str| Work::ALL.map(|work| set.engine_for(&key(place), work));
        assert_eq!(all("/work/a"), [None, Some("four"), Some("three")]);
        assert_eq!(all("/work/b"), [None, Some("two"), Some("three")]);
        assert_eq!(set.engines_in_use("one"), ["four", "one", "three", "two"]);

        let none = settings("{}");
        assert_eq!(none.engine_for(&key("/work/a"), Work::Checker), None);
        assert_eq!(none.engines_in_use("one"), ["one"]);
        assert!(serde_json::from_str::<Settings>(r#"{"engines": {"boat": "two"}}"#).is_err());
    }
}
