//! Validated identities and normalized policy inputs.

use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fmt::{self, Display},
    str::FromStr,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidValue {
    kind: &'static str,
}

impl Display for InvalidValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid {}", self.kind)
    }
}

impl Error for InvalidValue {}

macro_rules! identifier {
    ($name:ident, $kind:literal) => {
        #[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(try_from = "String")]
        pub struct $name(String);

        impl TryFrom<String> for $name {
            type Error = InvalidValue;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                let first = value.as_bytes().first();
                if value.len() <= 64
                    && first.is_some_and(u8::is_ascii_alphanumeric)
                    && value.bytes().all(is_identifier_byte)
                {
                    Ok(Self(value))
                } else {
                    Err(InvalidValue { kind: $kind })
                }
            }
        }

        impl FromStr for $name {
            type Err = InvalidValue;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::try_from(value.to_owned())
            }
        }

        impl Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
}

identifier!(ContractId, "contract identifier");
identifier!(ServerId, "server identifier");
identifier!(ToolId, "tool identifier");
identifier!(Action, "action");
identifier!(SessionId, "session identifier");
identifier!(PrincipalId, "principal identifier");
identifier!(WorkflowId, "workflow identifier");
identifier!(RequestId, "request identifier");
identifier!(DestinationId, "destination identifier");

/// Exact, case-sensitive resource label. Interpretation belongs to the tool binding.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(try_from = "String")]
pub struct ResourceLabel(String);

impl TryFrom<String> for ResourceLabel {
    type Error = InvalidValue;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.len() <= 256
            && value.split('/').all(|segment| {
                !matches!(segment, "" | "." | "..") && segment.bytes().all(is_identifier_byte)
            })
        {
            Ok(Self(value))
        } else {
            Err(InvalidValue {
                kind: "exact resource label",
            })
        }
    }
}

impl FromStr for ResourceLabel {
    type Err = InvalidValue;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::try_from(value.to_owned())
    }
}

impl Display for ResourceLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Selector {
    pub server: ServerId,
    pub tool: ToolId,
    pub action: Action,
    pub resource: ResourceLabel,
}

#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Classification {
    #[default]
    Public = 0,
    Internal = 1,
    Confidential = 2,
    Restricted = 3,
}

impl FromStr for Classification {
    type Err = InvalidValue;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "public" => Ok(Self::Public),
            "internal" => Ok(Self::Internal),
            "confidential" => Ok(Self::Confidential),
            "restricted" => Ok(Self::Restricted),
            _ => Err(InvalidValue {
                kind: "confidentiality classification",
            }),
        }
    }
}

/// Trusted binding metadata for the request and its maximum expected data classification.
#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DataFlow {
    Local {
        classification: Classification,
    },
    Transfer {
        classification: Classification,
        destination: DestinationId,
    },
}

impl DataFlow {
    pub fn classification(&self) -> Classification {
        match self {
            Self::Local { classification } | Self::Transfer { classification, .. } => {
                *classification
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: RequestId,
    pub selector: Selector,
    pub flow: DataFlow,
}

/// Explicit time in whole Unix seconds. Callers supply a trusted clock.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Timestamp(pub u64);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ContractDigest([u8; 32]);

impl ContractDigest {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl Display for ContractDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl Serialize for ContractDigest {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_use_bounded_exact_ascii() {
        for value in ["", ".hidden", "*", "a/b", "server:tool", "café", " x"] {
            assert!(value.parse::<ServerId>().is_err(), "{value:?}");
        }
        assert!("a".repeat(64).parse::<ServerId>().is_ok());
        assert!("a".repeat(65).parse::<ServerId>().is_err());
        assert_ne!(
            "Project-FS".parse::<ServerId>().unwrap(),
            "project-fs".parse::<ServerId>().unwrap()
        );
    }

    #[test]
    fn resource_labels_are_never_rewritten() {
        for value in [
            "",
            ".",
            "../notes",
            "notes/..",
            "notes/./overview.txt",
            "/notes",
            "notes//today",
            "notes/",
            "notes/*",
            "notes/?",
            "notes/%2e",
            "C:/notes",
            "notes\\today",
            "notes/white space",
        ] {
            assert!(value.parse::<ResourceLabel>().is_err(), "{value}");
        }
        let resource: ResourceLabel = "Notes/.index".parse().unwrap();
        assert_eq!(resource.to_string(), "Notes/.index");
    }
}

mod json;
pub use json::strict_json;
