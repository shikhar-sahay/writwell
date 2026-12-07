use serde::{
    Deserializer,
    de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Value};
use std::fmt;

struct Bounded<'a> {
    depth: usize,
    remaining: &'a mut usize,
}

impl<'de> DeserializeSeed<'de> for Bounded<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, decoder: D) -> Result<Value, D::Error> {
        if self.depth > 32 || *self.remaining == 0 {
            return Err(de::Error::custom("JSON depth or node limit exceeded"));
        }
        *self.remaining -= 1;
        decoder.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Bounded<'_> {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("bounded JSON without duplicate object keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut input: A) -> Result<Value, A::Error> {
        let mut fields = Map::new();
        while let Some(key) = input.next_key::<String>()? {
            if fields.contains_key(&key) {
                return Err(de::Error::custom("duplicate JSON key"));
            }
            let value = input.next_value_seed(Bounded {
                depth: self.depth + 1,
                remaining: self.remaining,
            })?;
            fields.insert(key, value);
        }
        Ok(Value::Object(fields))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut input: A) -> Result<Value, A::Error> {
        let mut elements = Vec::new();
        while let Some(value) = input.next_element_seed(Bounded {
            depth: self.depth + 1,
            remaining: self.remaining,
        })? {
            elements.push(value);
        }
        Ok(Value::Array(elements))
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
}

/// Decode an already byte-bounded JSON value while enforcing depth and node limits.
pub fn strict_json(bytes: &[u8], mut max_nodes: usize) -> Result<Value, serde_json::Error> {
    // serde_json may accept invalid UTF-8 in ignored positions. Check the entire input.
    std::str::from_utf8(bytes).map_err(|_| de::Error::custom("JSON must be UTF-8"))?;
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let value = Bounded {
        depth: 1,
        remaining: &mut max_nodes,
    }
    .deserialize(&mut decoder)?;
    decoder.end()?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::strict_json;

    #[test]
    fn limits_depth_and_nodes_while_parsing() {
        assert!(strict_json(b"{\"a\":[0,1,2]}", 4).is_err());
        assert!(strict_json(b"{\"a\":[0,1,2]}", 5).is_ok());
        let deeply_nested = format!("{}0{}", "[".repeat(40), "]".repeat(40));
        assert!(strict_json(deeply_nested.as_bytes(), 100).is_err());
        assert!(strict_json(b"{\"a\":0,\"\\u0061\":1}", 10).is_err());
    }
}
