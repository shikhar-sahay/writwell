use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Value};
use std::fmt;

struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        struct UniqueVisitor;

        impl<'de> Visitor<'de> for UniqueVisitor {
            type Value = Unique;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON without duplicate object keys")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut input: A) -> Result<Unique, A::Error> {
                let mut fields = Map::new();
                while let Some(key) = input.next_key::<String>()? {
                    if fields.contains_key(&key) {
                        return Err(de::Error::custom("duplicate JSON key"));
                    }
                    fields.insert(key, input.next_value::<Unique>()?.0);
                }
                Ok(Unique(Value::Object(fields)))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut input: A) -> Result<Unique, A::Error> {
                let mut elements = Vec::new();
                while let Some(Unique(element)) = input.next_element()? {
                    elements.push(element);
                }
                Ok(Unique(Value::Array(elements)))
            }

            fn visit_bool<E: de::Error>(self, value: bool) -> Result<Unique, E> {
                Ok(Unique(Value::Bool(value)))
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Unique, E> {
                Ok(Unique(Value::from(value)))
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Unique, E> {
                Ok(Unique(Value::from(value)))
            }
            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Unique, E> {
                Ok(Unique(Value::from(value)))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Unique, E> {
                Ok(Unique(Value::from(value)))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Unique, E> {
                Ok(Unique(Value::Null))
            }
        }

        decoder.deserialize_any(UniqueVisitor)
    }
}

/// Decode an already byte-bounded value with stricter structural limits.
pub fn strict_json(bytes: &[u8]) -> Result<Value, serde_json::Error> {
    // serde_json may accept invalid UTF-8 in ignored positions. Check the entire frame.
    std::str::from_utf8(bytes).map_err(|_| de::Error::custom("JSON must be UTF-8"))?;
    let value = serde_json::from_slice::<Unique>(bytes)?.0;
    validate_shape(&value, 1, &mut 32_768)?;
    Ok(value)
}

fn validate_shape(value: &Value, depth: usize, nodes: &mut usize) -> Result<(), serde_json::Error> {
    if depth > 32 || *nodes == 0 {
        return Err(de::Error::custom("JSON depth or node limit exceeded"));
    }
    *nodes -= 1;
    match value {
        Value::Object(fields) => {
            for value in fields.values() {
                validate_shape(value, depth + 1, nodes)?;
            }
        }
        Value::Array(elements) => {
            for value in elements {
                validate_shape(value, depth + 1, nodes)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_duplicates_after_key_decoding() {
        assert!(strict_json(br#"{"args":{"path":"allowed","p\u0061th":"other"}}"#).is_err());
        assert!(strict_json(br#"{"args":{"path":"allowed"}}"#).is_ok());
    }

    #[test]
    fn validates_encoding_and_shape() {
        assert!(strict_json(&[b'"', 255, b'"']).is_err());
        assert!(strict_json(format!("{}0{}", "[".repeat(40), "]".repeat(40)).as_bytes()).is_err());
        assert!(strict_json(b"{} {}").is_err());
    }
}
