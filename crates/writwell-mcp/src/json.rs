use serde_json::Value;

pub fn strict_json(bytes: &[u8]) -> Result<Value, serde_json::Error> {
    writwell_core::strict_json(bytes, 32_768)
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
