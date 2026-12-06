use writwell_core::{Classification, Timestamp};
use writwell_evidence::{
    Activation, Bundle, Bytes, Capture, Chain, Context, Coverage, Error, Event, PolicyState,
    SEMANTICS_VERSION, SessionChange, Signer, canonical, decode, hash, verify,
};

fn fixture(seed: u8, chain_id: u8) -> (Signer, Chain, Vec<writwell_evidence::Receipt>) {
    let signer = Signer::from_seed(&[seed; 32]);
    let context = Context {
        session: "synthetic".parse().unwrap(),
        contract: Bytes([2; 32]),
        configuration: Bytes([3; 32]),
        semantics: SEMANTICS_VERSION,
    };
    let mut chain = Chain::new(Bytes([chain_id; 32]), context, signer.public()).unwrap();
    let mut state = PolicyState {
        created_at: Timestamp(10),
        expires_at: Timestamp(30),
        as_of: Timestamp(10),
        revision: 0,
        consumed: 0,
        budget: 2,
        confidentiality: Classification::Public,
        terminated_at: None,
    };
    let first = signer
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
    chain.accept(&first).unwrap();
    let second = signer
        .issue(
            &chain,
            Timestamp(10),
            Event::Session {
                change: SessionChange::OperatorEnrolled,
                state,
            },
        )
        .unwrap();
    chain.accept(&second).unwrap();
    state.revision = 1;
    state.terminated_at = Some(Timestamp(11));
    state.as_of = Timestamp(11);
    let third = signer
        .issue(
            &chain,
            Timestamp(11),
            Event::Session {
                change: SessionChange::Terminated,
                state,
            },
        )
        .unwrap();
    chain.accept(&third).unwrap();
    (signer, chain, vec![first, second, third])
}

#[test]
fn independent_canonical_and_rfc8032_vectors() {
    let left: serde_json::Value = serde_json::from_str(r#"{"z":2,"a":"é"}"#).unwrap();
    let bytes = canonical(&left).unwrap();
    assert_eq!(bytes, r#"{"a":"é","z":2}"#.as_bytes());
    // Node.js crypto.createHash over the literal bytes d, NUL, and the UTF-8 JSON above.
    assert_eq!(
        hash("d", &bytes).to_string(),
        "09734cf554b4e517a3dbbbf69b2a1e765103aaeaac3158e8767b12cc72555927"
    );
    assert_ne!(hash("d", &bytes), hash("d2", &bytes));
    // RFC 8032 section 7.1, TEST 1.
    let seed: Bytes<32> = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"
        .parse()
        .unwrap();
    assert_eq!(
        Signer::from_seed(&seed.0).public().public_key.to_string(),
        "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
    );
    assert!(canonical(&serde_json::json!({"floating":1.0})).is_err());
    assert!(decode::<serde_json::Value>(br#"{"f":1,"\u0066":2}"#, 64, 10).is_err());
    assert!(decode::<serde_json::Value>(b"[[[0]]]", 4, 10).is_err());
}

#[test]
fn anchored_chain_rejects_tamper_and_valid_prefix_is_incomplete() {
    let (signer, chain, receipts) = fixture(8, 4);
    let trust = signer.public();
    let checkpoint = signer.checkpoint(&chain, Timestamp(12)).unwrap();
    let bundle = Bundle::from_receipts(trust.clone(), receipts.clone()).unwrap();
    let portable = Bundle::parse(&serde_json::to_vec_pretty(&bundle).unwrap()).unwrap();
    assert_eq!(
        verify(&portable, &trust, Some(&checkpoint))
            .unwrap()
            .coverage,
        Coverage::ValidCheckpointAnchored
    );
    let prefix = Bundle::from_receipts(trust.clone(), receipts[..2].to_vec()).unwrap();
    assert_eq!(
        verify(&prefix, &trust, None).unwrap().coverage,
        Coverage::ValidUnanchored
    );
    assert_eq!(
        verify(&prefix, &trust, Some(&checkpoint)).unwrap().coverage,
        Coverage::ValidPrefixIncompleteCheckpoint
    );
    let (_, _, another) = fixture(8, 5);
    let mut modified = receipts.clone();
    modified[1].body.at = Timestamp(11);
    let first = receipts[0].clone();
    let second = receipts[1].clone();
    let third = receipts[2].clone();
    for invalid in [
        modified,
        vec![first.clone(), third.clone()],
        vec![first.clone(), second.clone(), second.clone()],
        vec![first.clone(), third.clone(), second],
        vec![first, another[1].clone(), third],
    ] {
        assert!(
            verify(
                &Bundle::from_receipts(trust.clone(), invalid).unwrap(),
                &trust,
                None
            )
            .is_err()
        );
    }
    assert_eq!(
        verify(&portable, &Signer::from_seed(&[5; 32]).public(), None).unwrap_err(),
        Error::Key
    );
    let mut version = portable.clone();
    version.manifest.version = 0;
    assert_eq!(
        verify(&version, &trust, None).unwrap_err(),
        Error::Unsupported
    );
    let mut invalid_key = portable.key.clone();
    invalid_key.public_key = Bytes([0; 32]);
    assert!(verify(&portable, &invalid_key, None).is_err());
}
