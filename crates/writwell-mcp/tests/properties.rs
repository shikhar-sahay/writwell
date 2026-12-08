use serde_json::json;
use writwell_mcp::{
    CLIENT_CAPABILITIES, Incoming, Method, VERSION, VERSION_KEY, parse_client, strict_json,
};

const SEED: u64 = 0x62f0_24b6_93cc_50ad;

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[test]
fn bounded_seeded_json_corpus_preserves_roundtrips_and_rejects_invalid_buffers() {
    let mut state = SEED;
    for case in 0..4096_u64 {
        let value = json!({
            "case": case,
            "data": [next(&mut state), next(&mut state)],
            "text": format!("synthetic ℤ{state:016x}")
        });
        let valid = serde_json::to_vec(&value).unwrap();
        assert_eq!(strict_json(&valid).unwrap(), value, "case {case}");
        let size = (next(&mut state) % 191 + 1) as usize;
        let random = (0..size)
            .map(|_| next(&mut state) as u8)
            .collect::<Vec<_>>();
        if let Ok(decoded) = strict_json(&random) {
            assert_eq!(
                strict_json(&serde_json::to_vec(&decoded).unwrap()).unwrap(),
                decoded
            );
        }
        let mut invalid = valid;
        invalid.push(0xff);
        assert!(strict_json(&invalid).is_err(), "case {case}");
    }
}

#[test]
fn valid_request_ids_are_preserved_and_other_shapes_do_not_authorize_a_method() {
    let mut state = SEED;
    for case in 0..512 {
        let id = if case % 2 == 0 {
            json!(next(&mut state))
        } else {
            json!(format!("fixture-{case}"))
        };
        let mut value = json!({"jsonrpc":"2.0","id":id,"method":"tools/list","params":{"_meta":{
            (VERSION_KEY):VERSION, (CLIENT_CAPABILITIES): {}
        }}});
        let encoded = serde_json::to_vec(&value).unwrap();
        assert_eq!(
            parse_client(&encoded).unwrap(),
            Incoming::Request {
                id,
                method: Method::List
            }
        );
        value["id"] = json!([case]);
        let invalid = serde_json::to_vec(&value).unwrap();
        assert_eq!(parse_client(&invalid).unwrap_err().code, -32600);
    }
}
