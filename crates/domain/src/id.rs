use crate::Refusal;
use std::fmt;

/// Defines a server-minted id: a fixed prefix and 16 lower-case hex digits. The only ways to get one are `mint` and
/// `parse`, so a boat's name or a terminal address can never stand where an id belongs.
macro_rules! id {
    ($(#[$doc:meta])* $name:ident, $prefix:literal, $what:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[cfg_attr(
            feature = "serde",
            derive(serde::Serialize, serde::Deserialize),
            serde(try_from = "String", into = "String")
        )]
        pub struct $name(String);

        impl $name {
            pub const PREFIX: &'static str = $prefix;

            /// Makes the id from 64 random bits that the caller drew.
            pub fn mint(random: u64) -> Self {
                Self(format!(concat!($prefix, "{:016x}"), random))
            }

            pub fn parse(raw: &str) -> Result<Self, Refusal> {
                let digits = raw.strip_prefix($prefix).unwrap_or_default();
                let is_hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
                if digits.len() == 16 && digits.bytes().all(is_hex) {
                    Ok(Self(raw.to_owned()))
                } else {
                    // Never echo the input: it may be text an agent wrote.
                    Err(Refusal::invalid(concat!(
                        "that is not ", $what, " id (", $prefix, " and 16 hex digits)"
                    )))
                }
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl TryFrom<String> for $name {
            type Error = Refusal;

            fn try_from(raw: String) -> Result<Self, Refusal> {
                Self::parse(&raw)
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> String {
                id.0
            }
        }
    };
}

id!(
    /// A dock: one workspace's dockmaster and boats.
    DockId, "dk_", "a dock"
);
id!(
    /// A boat: one scope of work with its own working copy.
    BoatId, "bt_", "a boat"
);
id!(
    /// An agent keeps this id across restarts. A boat's skipper is the same agent in every session.
    AgentId, "ag_", "an agent"
);
id!(
    /// One run of an agent's process.
    SessionId, "run_", "a session"
);
id!(
    /// Names a credential without being one.
    TokenId, "tok_", "a token"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minted_ids_parse_and_keep_leading_zeroes() {
        assert_eq!(BoatId::mint(0x2a).as_str(), "bt_000000000000002a");
        assert_eq!(BoatId::parse("bt_000000000000002a"), Ok(BoatId::mint(0x2a)));
        assert_eq!(SessionId::mint(u64::MAX).as_str(), "run_ffffffffffffffff");
    }

    #[test]
    fn other_shapes_are_refused_without_echoing_them() {
        for raw in [
            "",
            "bt_",
            "kestrel-42",
            "ag_000000000000002a",
            "bt_000000000000002",
            "bt_000000000000002A",
            "bt_000000000000002g",
            " bt_000000000000002a",
            "bt_000000000000002a\n",
            "bt_00000000000002é",
        ] {
            let refusal = BoatId::parse(raw).expect_err(raw);
            assert_eq!(
                refusal,
                Refusal::invalid("that is not a boat id (bt_ and 16 hex digits)"),
                "raw={raw:?}"
            );
        }
    }
}
