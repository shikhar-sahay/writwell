use writwell_contract::{MAX_CONTRACT_BYTES, SchemaVersion, ValidationCode, compile};

const READ: &str = include_str!("../../../contracts/examples/local-read.yaml");
const UPDATE: &str = include_str!("../../../contracts/examples/approved-update.yaml");

#[test]
fn compiles_both_synthetic_examples() {
    let policy = compile(READ.as_bytes()).unwrap();
    assert_eq!(policy.policy().schema_version(), SchemaVersion::V1Alpha1);
    assert_eq!(policy.policy().id().to_string(), "review-notes");
    assert_eq!(policy.policy().session().budget().max_dispatches(), 2);
    assert!(compile(UPDATE.as_bytes()).is_ok());
}

#[test]
fn preserves_canonical_identity_under_presentation_changes() {
    let expected = compile(READ.as_bytes()).unwrap();
    let equivalent = r#"
"session": {max_duration_seconds: 3600, max_dispatches: 2}
information_flow: {deny: [], destinations: {}}
approvals: []
denials: [{resource: notes/private.txt, action: read, tool: read_text_file, server: project-fs}]
permissions: [{tool: read_text_file, action: read, server: project-fs, resource: "notes/overview.txt"}]
objective: 'Review a local project note.'
revision: 1
id: "review-notes"
api_version: writwell.aec/v1alpha1
...
"#;
    let equivalent = compile(equivalent.replace('\n', "\r\n").as_bytes()).unwrap();
    assert_eq!(expected.canonical_json(), equivalent.canonical_json());
    assert_eq!(expected.digest(), equivalent.digest());
    for (before, after) in [
        ("revision: 1", "revision: 2"),
        ("max_dispatches: 2", "max_dispatches: 3"),
        ("notes/overview.txt", "notes/review.txt"),
        ("project-fs", "another-fs"),
        ("read_text_file", "read_note"),
        ("action: read", "action: inspect"),
        ("local project note", "shared project note"),
    ] {
        let changed = compile(READ.replace(before, after).as_bytes()).unwrap();
        assert_ne!(expected.digest(), changed.digest(), "{before}");
    }
}

#[test]
fn rejects_duplicate_and_unknown_fields_at_any_depth() {
    for (before, after, code) in [
        (
            "revision: 1",
            "revision: 1\n'revision': 2",
            ValidationCode::DuplicateKey,
        ),
        (
            "max_dispatches: 2",
            "max_dispatches: 2\n  max_dispatches: 3",
            ValidationCode::DuplicateKey,
        ),
        (
            "action: read",
            "action: read\n    action: update",
            ValidationCode::DuplicateKey,
        ),
        (
            "approvals: []",
            "approvals: []\ninvariants: []",
            ValidationCode::InvalidShape,
        ),
        (
            "max_dispatches: 2",
            "max_dispatches: 2\n  retries: 3",
            ValidationCode::InvalidShape,
        ),
        (
            "action: read",
            "action: read\n    pattern: all",
            ValidationCode::InvalidShape,
        ),
    ] {
        let err = compile(READ.replace(before, after).as_bytes()).unwrap_err();
        assert_eq!(err.code, code, "{err}");
    }
}

#[test]
fn rejects_invalid_or_unsupported_policy_values() {
    for (before, after, code) in [
        ("v1alpha1", "v2", ValidationCode::UnsupportedSchema),
        (
            "max_dispatches: 2",
            "max_dispatches: 0",
            ValidationCode::InvalidBudget,
        ),
        (
            "max_dispatches: 2",
            "max_dispatches: 100001",
            ValidationCode::InvalidBudget,
        ),
        (
            "max_dispatches: 2",
            "max_dispatches: '2'",
            ValidationCode::InvalidShape,
        ),
        (
            "max_dispatches: 2",
            "max_dispatches: 02",
            ValidationCode::UnsupportedYaml,
        ),
        (
            "max_dispatches: 2",
            "max_dispatches: -2",
            ValidationCode::UnsupportedYaml,
        ),
        (
            "max_dispatches: 2",
            "max_dispatches: 2.0",
            ValidationCode::UnsupportedYaml,
        ),
        (
            "max_dispatches: 2",
            "max_dispatches: 2\n  max_duration_seconds: 0",
            ValidationCode::InvalidSessionConstraint,
        ),
        ("project-fs", "project/fail", ValidationCode::InvalidShape),
        (
            "notes/overview.txt",
            "notes/../vault",
            ValidationCode::InvalidShape,
        ),
        (
            "notes/overview.txt",
            "notes/*",
            ValidationCode::InvalidShape,
        ),
        (
            "notes/overview.txt",
            "notes//blank",
            ValidationCode::InvalidShape,
        ),
    ] {
        let err = compile(READ.replace(before, after).as_bytes()).unwrap_err();
        assert_eq!(err.code, code, "{err}");
    }
}

#[test]
fn rejects_invalid_rule_relationships() {
    let unbound = UPDATE.replacen("notes/overview.txt", "notes/change.txt", 1);
    assert_eq!(
        compile(unbound.as_bytes()).unwrap_err().code,
        ValidationCode::UnboundApproval
    );
    let unknown = UPDATE.replace("to: review-note", "to: unknown");
    assert_eq!(
        compile(unknown.as_bytes()).unwrap_err().code,
        ValidationCode::UnknownDestination
    );
    let duplicate = UPDATE.replace("denials:", "  - {server: project-fs, tool: edit_file, action: update, resource: notes/overview.txt}\ndenials:");
    assert_eq!(
        compile(duplicate.as_bytes()).unwrap_err().code,
        ValidationCode::DuplicateRule
    );
}

#[test]
fn fails_closed_for_adversarial_yaml() {
    for (input, code) in [
        (
            format!("{READ}\n---\n{READ}"),
            ValidationCode::MultipleDocuments,
        ),
        (
            format!("%YAML 1.2\n---\n{READ}"),
            ValidationCode::UnsupportedYaml,
        ),
        (
            READ.replace("id: review-notes", "id: &id review-notes"),
            ValidationCode::UnsupportedYaml,
        ),
        (
            READ.replace("id: review-notes", "id: *id"),
            ValidationCode::UnsupportedYaml,
        ),
        (
            READ.replace("id: review-notes", "id: !!str review-notes"),
            ValidationCode::UnsupportedYaml,
        ),
        (
            READ.replace("approvals: []", "<<: {}"),
            ValidationCode::UnsupportedYaml,
        ),
        (
            READ.replace(
                "objective: Review a local project note.",
                "objective: |\n  Review a note",
            ),
            ValidationCode::UnsupportedYaml,
        ),
        (
            READ.replace("approvals: []", "approvals: [{"),
            ValidationCode::MalformedYaml,
        ),
        (format!("{READ}\0garbage"), ValidationCode::UnsupportedYaml),
        (format!("\u{feff}{READ}"), ValidationCode::UnsupportedYaml),
        (
            format!("{READ}\nprobe: {}0{}", "[".repeat(17), "]".repeat(17)),
            ValidationCode::InputLimit,
        ),
        (
            " ".repeat(MAX_CONTRACT_BYTES + 1),
            ValidationCode::InputLimit,
        ),
    ] {
        let err = compile(input.as_bytes()).unwrap_err();
        assert_eq!(err.code, code, "{err}");
    }
    assert_eq!(
        compile(&[0xff]).unwrap_err().code,
        ValidationCode::InvalidUtf8
    );
}

#[test]
fn every_ordering_of_independent_rules_has_the_same_identity() {
    let rules = [
        "notes/overview.txt",
        "notes/agenda.txt",
        "notes/archive.txt",
    ]
    .map(|resource| {
        format!(
            "  - {{server: project-fs, tool: read_text_file, action: read, resource: {resource}}}\n"
        )
    });
    let (prefix, policy) = READ.split_once("permissions:\n").unwrap();
    let (_, rest) = policy.split_once("denials:").unwrap();
    let mut reference = None;
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let stanza = order.map(|index| rules[index].as_str()).concat();
        let source = format!("{prefix}permissions:\n{stanza}denials:{rest}");
        let compiled = compile(source.as_bytes()).unwrap();
        assert_eq!(
            *reference.get_or_insert(compiled.digest()),
            compiled.digest()
        );
    }
}

#[test]
fn bounds_yaml_node_count_even_below_the_byte_limit() {
    let text = format!("{}\nprobe: [{}0]", READ, "0,".repeat(8_192));
    assert!(text.len() < MAX_CONTRACT_BYTES);
    assert_eq!(
        compile(text.as_bytes()).unwrap_err().code,
        ValidationCode::InputLimit
    );
}
