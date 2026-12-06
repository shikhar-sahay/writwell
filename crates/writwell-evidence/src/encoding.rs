use serde::{Deserialize, Deserializer, Serialize, Serializer, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{fmt, str::FromStr};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Bytes<const N: usize>(pub [u8; N]);

impl<const N: usize> fmt::Display for Bytes<N> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl<const N: usize> FromStr for Bytes<N> {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        if text.len() != N * 2 {
            return Err(Error::Encoding);
        }
        let mut output = [0; N];
        for (index, pair) in text.as_bytes().as_chunks::<2>().0.iter().enumerate() {
            let digit = |byte| match byte {
                b'0'..=b'9' => Ok(byte - b'0'),
                b'a'..=b'f' => Ok(byte - b'a' + 10),
                _ => Err(Error::Encoding),
            };
            output[index] = digit(pair[0])? * 16 + digit(pair[1])?;
        }
        Ok(Self(output))
    }
}

impl<const N: usize> Serialize for Bytes<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de, const N: usize> Deserialize<'de> for Bytes<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Error {
    Encoding,
    Unsupported,
    Limit,
    Key,
    Signature,
    Context,
    Continuity,
    Manifest,
    Checkpoint,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Encoding => "invalid evidence encoding",
            Self::Unsupported => "unsupported evidence format, algorithm or semantics",
            Self::Limit => "evidence resource limit exceeded",
            Self::Key => "untrusted or invalid signing key",
            Self::Signature => "invalid evidence signature",
            Self::Context => "inconsistent evidence context",
            Self::Continuity => "broken evidence sequence or previous link",
            Self::Manifest => "inconsistent evidence manifest",
            Self::Checkpoint => "incompatible trusted checkpoint",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for Error {}

pub fn decode<T: DeserializeOwned>(
    bytes: &[u8],
    max_bytes: usize,
    max_nodes: usize,
) -> Result<T, Error> {
    if bytes.len() > max_bytes {
        return Err(Error::Limit);
    }
    let value = writwell_core::strict_json(bytes, max_nodes).map_err(|_| Error::Encoding)?;
    serde_json::from_value(value).map_err(|_| Error::Encoding)
}

/// Version 1 canonical JSON is compact, recursively UTF-8-key-sorted and integer-only.
pub fn canonical(value: &impl Serialize) -> Result<Vec<u8>, Error> {
    let mut value = serde_json::to_value(value).map_err(|_| Error::Encoding)?;
    validate_numbers(&value)?;
    value.sort_all_objects();
    serde_json::to_vec(&value).map_err(|_| Error::Encoding)
}

fn validate_numbers(value: &serde_json::Value) -> Result<(), Error> {
    match value {
        serde_json::Value::Number(number) if !(number.is_i64() || number.is_u64()) => {
            Err(Error::Encoding)
        }
        serde_json::Value::Object(object) => object.values().try_for_each(validate_numbers),
        serde_json::Value::Array(elements) => elements.iter().try_for_each(validate_numbers),
        _ => Ok(()),
    }
}

/// Each fixed ASCII domain ends with an unambiguous zero delimiter.
pub fn hash(domain: &'static str, bytes: &[u8]) -> Bytes<32> {
    let mut hash = Sha256::new();
    hash.update(domain.as_bytes());
    hash.update([0]);
    hash.update(bytes);
    Bytes(hash.finalize().into())
}
