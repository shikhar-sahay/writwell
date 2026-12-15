use serde_json::{Map, Value, json};
use writwell_core::{Classification, Timestamp};
use writwell_evidence::{
    Activation, Bundle, Bytes, Capture, Chain, Context, Coverage, Event, PolicyState,
    SEMANTICS_VERSION, Signer, canonical, verify,
};

#[test]
fn independently_keyed_checkpoints_and_canonical_fields_hold_across_seeded_chains() {
    for seed in 1_u8..=64 {
        let signer = Signer::from_seed(&[seed; 32]);
        let other = Signer::from_seed(&[seed ^ 0xff; 32]);
        let context = Context {
            session: "synthetic".parse().unwrap(),
            contract: Bytes([seed; 32]),
            configuration: Bytes([3; 32]),
            semantics: SEMANTICS_VERSION,
        };
        let mut chain = Chain::new(Bytes([seed ^ 0x55; 32]), context, signer.public()).unwrap();
        let state = PolicyState {
            created_at: Timestamp(10),
            expires_at: Timestamp(110),
            as_of: Timestamp(10),
            revision: 0,
            consumed: 0,
            budget: 2,
            confidentiality: Classification::Public,
            terminated_at: None,
        };
        let receipt = signer
            .issue(
                &chain,
                Timestamp(10),
                Event::Activation {
                    activation: Activation::SessionCreated,
                    capture: Capture::EvidenceOnly,
                    state,
                },
            )
            .unwrap();
        chain.accept(&receipt).unwrap();
        let checkpoint = signer.checkpoint(&chain, Timestamp(11)).unwrap();
        let trusted = signer.public();
        let bundle = Bundle::from_receipts(trusted.clone(), vec![receipt]).unwrap();
        let raw = serde_json::to_value(&bundle).unwrap();
        let shuffled = Value::Object(
            raw.as_object()
                .unwrap()
                .iter()
                .rev()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect::<Map<_, _>>(),
        );
        assert_eq!(canonical(&raw).unwrap(), canonical(&shuffled).unwrap());
        let repacked = Bundle::parse(&serde_json::to_vec_pretty(&shuffled).unwrap()).unwrap();
        assert_eq!(
            verify(&repacked, &trusted, Some(&checkpoint))
                .unwrap()
                .coverage,
            Coverage::ValidCheckpointAnchored
        );
        assert!(verify(&repacked, &other.public(), Some(&checkpoint)).is_err());
        let mut bad = raw;
        bad["receipts"][0]["signature"] = json!("0".repeat(128));
        let bad = Bundle::parse(&serde_json::to_vec(&bad).unwrap()).unwrap();
        assert!(verify(&bad, &trusted, Some(&checkpoint)).is_err());
    }
}
