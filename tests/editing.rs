//! Regression suite for editing, paste and undo/redo (ENV-T068).
//!
//! Failure messages carry only case names, node indices and counts, never
//! keys, values or document bytes (PRD §8.2).

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "integration tests may panic with content-free context"
)]

use std::sync::Arc;

use envy::domain::{
    codec::{ConversionReason, EncodeContext, decode, encode},
    document::{EnvDocument, EnvNode, NodeId, NodeKind},
    edit::{
        ConversionPolicy, EditError, SetValueOutcome, insert_assignment, remove_assignment,
        set_value,
    },
    history::{EditHistory, EditRequest},
    parser::parse,
    paste::{PasteDecision, PastePlan},
    redact::Redacted,
    syntax::{AssignmentSyntax, LineTerminator, QuoteStyle},
};
use envy::services::{
    document_service::{DocumentSession, SaveOutcome},
    storage::{
        DocumentStorage, ResourceRef,
        fake::{FakeStorage, snapshot_from_bytes},
    },
};

const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";
const BOM: &[u8] = b"\xEF\xBB\xBF";

fn parse_ok(bytes: &[u8]) -> EnvDocument {
    parse(bytes.to_vec()).expect("document parses")
}

fn live_node(doc: &EnvDocument, index: usize) -> &EnvNode {
    doc.nodes()
        .iter()
        .filter(|node| !node.is_removed())
        .nth(index)
        .expect("live node index")
}

fn live_count(doc: &EnvDocument) -> usize {
    doc.nodes().iter().filter(|node| !node.is_removed()).count()
}

fn live_bytes(doc: &EnvDocument) -> Vec<Vec<u8>> {
    doc.nodes()
        .iter()
        .filter(|node| !node.is_removed())
        .map(|node| doc.current_bytes(node).expect("node bytes").to_vec())
        .collect()
}

fn bytes_of(doc: &EnvDocument, id: NodeId) -> Vec<u8> {
    let node = doc.node(id).expect("known node");
    doc.current_bytes(node).expect("node bytes").to_vec()
}

fn raw_bytes(doc: &EnvDocument) -> Vec<Vec<u8>> {
    doc.nodes()
        .iter()
        .filter(|node| !node.is_removed() && matches!(node.kind(), NodeKind::Raw))
        .map(|node| doc.current_bytes(node).expect("raw bytes").to_vec())
        .collect()
}

fn assignment(doc: &EnvDocument, index: usize) -> AssignmentSyntax {
    match live_node(doc, index).kind() {
        NodeKind::Assignment(syntax) => syntax.clone(),
        _ => panic!("node {index} is not an assignment"),
    }
}

fn node_text(doc: &EnvDocument, index: usize) -> &str {
    let node = live_node(doc, index);
    std::str::from_utf8(doc.current_bytes(node).expect("node bytes")).expect("utf8 node")
}

fn displayed(doc: &EnvDocument, index: usize) -> String {
    let syntax = assignment(doc, index);
    let raw = node_text(doc, index)
        .get(syntax.value_range.clone())
        .expect("value range inside node");
    decode(syntax.quote, raw)
}

fn assert_displayed(doc: &EnvDocument, index: usize, expected: &str, case: &str) {
    assert!(
        displayed(doc, index) == expected,
        "{case}: node {index} value"
    );
}

fn assert_untouched_identical(
    before: &EnvDocument,
    after: &EnvDocument,
    edited: usize,
    case: &str,
) {
    let before = live_bytes(before);
    let after = live_bytes(after);
    assert_eq!(before.len(), after.len(), "{case}: live node count");
    for (index, (before, after)) in before.iter().zip(after.iter()).enumerate() {
        if index != edited {
            assert!(before == after, "{case}: node {index} changed");
        }
    }
}

/// Absolute byte offsets of live node `index` in the serialization, BOM included.
fn serialized_span(doc: &EnvDocument, index: usize) -> (usize, usize) {
    let mut start = doc.body_start();
    for node in doc
        .nodes()
        .iter()
        .filter(|node| !node.is_removed())
        .take(index)
    {
        start += doc.current_bytes(node).expect("node bytes").len();
    }
    let length = doc
        .current_bytes(live_node(doc, index))
        .expect("node bytes")
        .len();
    (start, start + length)
}

fn assignments_with_key(doc: &EnvDocument, key: &str) -> usize {
    doc.nodes()
        .iter()
        .filter(|node| !node.is_removed())
        .filter(|node| matches!(node.kind(), NodeKind::Assignment(syntax) if syntax.key.expose() == key))
        .count()
}

fn open_session(bytes: &[u8]) -> (Arc<FakeStorage>, DocumentSession) {
    let storage = Arc::new(FakeStorage::default());
    let resource = ResourceRef::from_uri(format!("{SENTINEL}.env"));
    storage
        .set_snapshot(&resource, Some(snapshot_from_bytes(bytes.to_vec())))
        .expect("seed snapshot");
    let session = DocumentSession::open(storage.clone(), resource).expect("open session");
    (storage, session)
}

fn session_bytes(session: &DocumentSession) -> Vec<u8> {
    session.document().expect("editable document").serialize()
}

struct SetValueCase {
    name: &'static str,
    source: &'static str,
    value: String,
    policy: ConversionPolicy,
    quote: QuoteStyle,
    is_multiline: bool,
}

/// Item 1: every quote style, Unicode and newlines, with untouched spans kept.
#[test]
fn set_value_keeps_every_untouched_node_in_all_quote_styles() {
    const UNQUOTED: &str = "# head\nHEAD='one'\nTARGET=plain\nTAIL=\"two\"\n";
    const SINGLE: &str = "# head\nHEAD='one'\nTARGET='plain'\nTAIL=\"two\"\n";
    const DOUBLE: &str = "# head\nHEAD='one'\nTARGET=\"plain\"\nTAIL=\"two\"\n";
    const MULTI_DOUBLE: &str = "# head\nHEAD='one'\nTARGET=\"plain\nmore\"\nTAIL=\"two\"\n";
    const MULTI_SINGLE: &str = "# head\nHEAD='one'\nTARGET='plain\nmore'\nTAIL=\"two\"\n";

    let unicode = format!("é世😀 {SENTINEL}");
    let lines = format!("first line\nsecond line {SENTINEL}");
    let apostrophe = format!("it's {SENTINEL}");
    let escaped = format!("q\"{SENTINEL}\\tail");

    let cases = [
        SetValueCase {
            name: "unquoted unicode",
            source: UNQUOTED,
            value: unicode.clone(),
            policy: ConversionPolicy::Reject,
            quote: QuoteStyle::Unquoted,
            is_multiline: false,
        },
        SetValueCase {
            name: "single quoted unicode",
            source: SINGLE,
            value: unicode.clone(),
            policy: ConversionPolicy::Reject,
            quote: QuoteStyle::Single,
            is_multiline: false,
        },
        SetValueCase {
            name: "double quoted unicode",
            source: DOUBLE,
            value: unicode,
            policy: ConversionPolicy::Reject,
            quote: QuoteStyle::Double,
            is_multiline: false,
        },
        SetValueCase {
            name: "multiline double newlines",
            source: MULTI_DOUBLE,
            value: lines.clone(),
            policy: ConversionPolicy::Reject,
            quote: QuoteStyle::Double,
            is_multiline: true,
        },
        SetValueCase {
            name: "multiline single newlines",
            source: MULTI_SINGLE,
            value: lines.clone(),
            policy: ConversionPolicy::Reject,
            quote: QuoteStyle::Single,
            is_multiline: true,
        },
        SetValueCase {
            name: "unquoted newline conversion",
            source: UNQUOTED,
            value: lines.clone(),
            policy: ConversionPolicy::ConvertToDouble,
            quote: QuoteStyle::Double,
            is_multiline: false,
        },
        SetValueCase {
            name: "single line single newlines",
            source: SINGLE,
            value: lines.clone(),
            policy: ConversionPolicy::Reject,
            quote: QuoteStyle::Single,
            is_multiline: true,
        },
        SetValueCase {
            name: "single line double newlines",
            source: DOUBLE,
            value: lines,
            policy: ConversionPolicy::Reject,
            quote: QuoteStyle::Double,
            is_multiline: false,
        },
        SetValueCase {
            name: "single quote conversion",
            source: SINGLE,
            value: apostrophe,
            policy: ConversionPolicy::ConvertToDouble,
            quote: QuoteStyle::Double,
            is_multiline: false,
        },
        SetValueCase {
            name: "double escapes",
            source: DOUBLE,
            value: escaped,
            policy: ConversionPolicy::Reject,
            quote: QuoteStyle::Double,
            is_multiline: false,
        },
    ];

    for case in cases {
        let target = 2;
        let original = parse_ok(case.source.as_bytes());
        let node_id = live_node(&original, target).id();
        let mut doc = original.clone();
        let outcome = set_value(&mut doc, node_id, &case.value, case.policy).expect("set value");
        assert!(
            matches!(outcome, SetValueOutcome::Applied(_)),
            "{}: edit must apply",
            case.name
        );
        assert!(doc.check_invariants().is_ok(), "{}: invariants", case.name);

        let syntax = assignment(&doc, target);
        assert!(syntax.quote == case.quote, "{}: quote style", case.name);
        assert!(
            syntax.is_multiline == case.is_multiline,
            "{}: multiline flag",
            case.name
        );
        assert_displayed(&doc, target, &case.value, case.name);
        assert_untouched_identical(&original, &doc, target, case.name);
        assert!(
            doc.serialize() != original.serialize(),
            "{}: bytes did not change",
            case.name
        );

        let reparsed = parse_ok(&doc.serialize());
        assert_displayed(&reparsed, target, &case.value, case.name);
    }
}

/// Item 1: the edited node keeps its `export` prefix and inline comment.
#[test]
fn set_value_keeps_prefix_and_inline_comment_of_the_edited_node() {
    const SOURCE: &str = "HEAD='one'\nexport TARGET=plain # note\nTAIL=\"two\"\n";
    for (name, value, policy) in [
        (
            "prefix unquoted",
            SENTINEL.to_owned(),
            ConversionPolicy::Reject,
        ),
        (
            "prefix converted",
            format!("a b\n{SENTINEL}"),
            ConversionPolicy::ConvertToDouble,
        ),
    ] {
        let original = parse_ok(SOURCE.as_bytes());
        let node_id = live_node(&original, 1).id();
        let mut doc = original.clone();
        let outcome = set_value(&mut doc, node_id, &value, policy).expect("set value");
        assert!(
            matches!(outcome, SetValueOutcome::Applied(_)),
            "{name}: edit must apply"
        );
        let text = node_text(&doc, 1);
        assert!(text.starts_with("export TARGET="), "{name}: prefix lost");
        assert!(text.ends_with(" # note\n"), "{name}: inline comment lost");
        assert_displayed(&doc, 1, &value, name);
        assert_untouched_identical(&original, &doc, 1, name);
        assert_displayed(&parse_ok(&doc.serialize()), 1, &value, name);
    }
}

/// Item 2: duplicate keys are independent occurrences.
#[test]
fn duplicate_keys_keep_unselected_occurrences() {
    let source = "A=1\nB=2\nA=3\n# between\nA=\"4\"\n";
    let original = parse_ok(source.as_bytes());
    let ids = [
        live_node(&original, 0).id(),
        live_node(&original, 2).id(),
        live_node(&original, 4).id(),
    ];
    let expected_after_removal = [
        "B=2\nA=3\n# between\nA=\"4\"\n",
        "A=1\nB=2\n# between\nA=\"4\"\n",
        "A=1\nB=2\nA=3\n# between\n",
    ];

    for (slot, expected) in expected_after_removal.into_iter().enumerate() {
        let mut doc = original.clone();
        remove_assignment(&mut doc, ids[slot]).expect("remove selected occurrence");
        assert!(
            doc.serialize() == expected.as_bytes(),
            "remove {slot}: bytes"
        );
        assert!(doc.check_invariants().is_ok(), "remove {slot}: invariants");
        for (other_slot, other_id) in ids.iter().enumerate() {
            if other_slot == slot {
                continue;
            }
            let node = doc.node(*other_id).expect("kept occurrence");
            assert!(
                !node.is_removed(),
                "remove {slot}: occurrence {other_slot} disappeared"
            );
            assert!(
                bytes_of(&doc, *other_id) == bytes_of(&original, *other_id),
                "remove {slot}: occurrence {other_slot} changed"
            );
        }
        assert!(
            doc.node(ids[slot]).expect("tombstone").is_removed(),
            "remove {slot}: selected occurrence survived"
        );
        assert_eq!(
            assignments_with_key(&doc, "A"),
            2,
            "remove {slot}: remaining occurrences"
        );
        let reparsed = parse_ok(&doc.serialize());
        assert_eq!(
            assignments_with_key(&reparsed, "A"),
            2,
            "remove {slot}: reparsed occurrences"
        );
    }

    let mut edited = original.clone();
    set_value(&mut edited, ids[1], SENTINEL, ConversionPolicy::Reject).expect("set duplicate");
    assert_displayed(&edited, 2, SENTINEL, "set duplicate");
    for (other_slot, other_id) in ids.iter().enumerate() {
        if other_slot == 1 {
            continue;
        }
        assert!(
            bytes_of(&edited, *other_id) == bytes_of(&original, *other_id),
            "set duplicate: occurrence {other_slot} changed"
        );
    }

    let mut inserted = original.clone();
    insert_assignment(&mut inserted, "A", SENTINEL, ConversionPolicy::Reject)
        .expect("insert duplicate key");
    assert_eq!(
        assignments_with_key(&inserted, "A"),
        4,
        "insert duplicate: count"
    );
    for (slot, id) in ids.iter().enumerate() {
        assert!(
            bytes_of(&inserted, *id) == bytes_of(&original, *id),
            "insert duplicate: occurrence {slot} changed"
        );
    }
    assert_displayed(
        &inserted,
        live_count(&inserted) - 1,
        SENTINEL,
        "insert duplicate",
    );
}

/// Item 3: a paste batch undoes to the original and redoes to the batch state.
#[test]
fn paste_batch_undo_and_redo_are_byte_exact() {
    let source = b"A=first\r\n# keep\r\nA=second";
    let mut history = EditHistory::new(parse_ok(source)).expect("history");
    let original = history.document().serialize();
    let first_id = live_node(history.document(), 0).id();
    let chosen_id = live_node(history.document(), 2).id();
    let first_bytes = bytes_of(history.document(), first_id);

    let multiline_value = format!("multi\nline {SENTINEL}");
    let clipboard = format!("A='{multiline_value}'\nNEW=\"one\ntwo {SENTINEL}\"\n");

    let staged = {
        let document = history.document();
        let mut plan = PastePlan::new(document, &clipboard).expect("paste plan");
        let line = plan
            .entries()
            .iter()
            .find(|entry| entry.key.expose() == "A")
            .expect("A entry")
            .line;
        plan.decide(line, PasteDecision::ReplaceOccurrence(chosen_id))
            .expect("replace chosen occurrence");
        plan.finish().expect("finish paste")
    };
    assert!(
        history.document().serialize() == original,
        "paste preview mutated the target"
    );

    let command = history.commit_paste(staged).expect("commit paste");
    assert!(command.is_some(), "paste must produce a batch command");
    let after_batch = history.document().serialize();
    assert!(after_batch != original, "paste batch did not change bytes");
    assert_eq!(live_count(history.document()), 4, "paste batch: nodes");
    assert!(
        bytes_of(history.document(), first_id) == first_bytes,
        "paste batch: other duplicate changed"
    );
    assert!(
        !history
            .document()
            .node(chosen_id)
            .expect("chosen node")
            .is_removed(),
        "paste batch: chosen node removed"
    );
    assert_displayed(history.document(), 2, &multiline_value, "paste replace");
    assert_displayed(
        history.document(),
        3,
        &format!("one\ntwo {SENTINEL}"),
        "paste add",
    );

    assert!(history.undo().expect("undo paste"), "paste undo");
    assert!(
        history.document().serialize() == original,
        "paste undo bytes"
    );
    assert_eq!(live_count(history.document()), 3, "paste undo: nodes");
    assert_displayed(history.document(), 2, "second", "paste undo value");

    assert!(history.redo().expect("redo paste"), "paste redo");
    assert!(
        history.document().serialize() == after_batch,
        "paste redo bytes"
    );
    assert_eq!(live_count(history.document()), 4, "paste redo: nodes");
    assert!(
        history.document().check_invariants().is_ok(),
        "paste redo: invariants"
    );
    let reparsed = parse_ok(&after_batch);
    assert!(
        reparsed.serialize() == after_batch,
        "paste batch: reparse round trip"
    );
    assert_displayed(&reparsed, 2, &multiline_value, "paste replace reparsed");
    assert_displayed(
        &reparsed,
        3,
        &format!("one\ntwo {SENTINEL}"),
        "paste add reparsed",
    );
}

/// Item 4: undo after a save is dirty again; redo returns to the saved state.
#[test]
fn undo_after_save_is_dirty_and_redo_is_clean() {
    let original = b"A=1\r\nB='two'\r\n";
    let (storage, mut session) = open_session(original);
    assert!(!session.is_dirty(), "fresh session: clean");

    let node_id = live_node(session.document().expect("document"), 0).id();
    let value = format!("é世😀 {SENTINEL}");
    session
        .apply(EditRequest::SetValue {
            node_id,
            value: Redacted::new(value.as_str()),
            policy: ConversionPolicy::Reject,
        })
        .expect("apply edit");
    assert!(session.is_dirty(), "edited session: dirty");

    assert!(session.save() == Ok(SaveOutcome::Saved), "save");
    assert!(!session.is_dirty(), "saved session: clean");
    let saved = session_bytes(&session);
    let disk = storage.read(session.resource()).expect("disk read");
    assert!(disk.bytes.expose() == &saved, "saved bytes on disk");

    assert!(session.undo().expect("undo after save"), "undo");
    assert!(session.is_dirty(), "undo after save: dirty");
    assert!(session_bytes(&session) == original, "undo bytes");

    assert!(session.redo().expect("redo after undo"), "redo");
    assert!(!session.is_dirty(), "redo to saved: clean");
    assert!(session_bytes(&session) == saved, "redo bytes");
}

struct RejectCase {
    name: &'static str,
    source: &'static str,
    value: String,
    reason: ConversionReason,
}

/// Item 5: codec rejections report the documented reason and change nothing.
#[test]
fn codec_rejections_leave_the_document_unchanged() {
    let cases = [
        RejectCase {
            name: "unquoted newline",
            source: "A=1\n",
            value: format!("line one\nline two {SENTINEL}"),
            reason: ConversionReason::ContainsNewline,
        },
        RejectCase {
            name: "unquoted edge whitespace",
            source: "A=1\n",
            value: format!(" padded {SENTINEL} "),
            reason: ConversionReason::EdgeWhitespace,
        },
        RejectCase {
            name: "unquoted trailing comment",
            source: "A=1\n",
            value: format!("a # {SENTINEL}"),
            reason: ConversionReason::RoundTripMismatch,
        },
        RejectCase {
            name: "single quoted apostrophe",
            source: "A='1'\n",
            value: format!("it's {SENTINEL}"),
            reason: ConversionReason::ContainsQuote,
        },
        RejectCase {
            name: "single quoted carriage return",
            source: "A='1'\n",
            value: format!("a\rb {SENTINEL}"),
            reason: ConversionReason::ContainsCarriageReturn,
        },
    ];

    for case in cases {
        let original = parse_ok(case.source.as_bytes());
        let node_id = live_node(&original, 0).id();
        let mut doc = original.clone();
        let result = set_value(&mut doc, node_id, &case.value, ConversionPolicy::Reject);
        match result {
            Err(EditError::NeedsConversion(needs)) => {
                assert!(
                    needs.to == QuoteStyle::Double,
                    "{}: conversion target",
                    case.name
                );
                assert!(needs.reason == case.reason, "{}: reason", case.name);
            }
            _ => panic!("{}: expected a conversion error", case.name),
        }
        assert!(
            doc.serialize() == original.serialize(),
            "{}: document changed",
            case.name
        );
        assert!(doc.check_invariants().is_ok(), "{}: invariants", case.name);
        assert!(
            doc.node(node_id).expect("node").replacement().is_none(),
            "{}: replacement was recorded",
            case.name
        );
    }

    for policy in [ConversionPolicy::Reject, ConversionPolicy::ConvertToDouble] {
        let original = parse_ok(b"A='1'\n");
        let node_id = live_node(&original, 0).id();
        let mut doc = original.clone();
        assert!(
            set_value(&mut doc, node_id, "a\0b", policy) == Err(EditError::Unrepresentable),
            "NUL must be unrepresentable"
        );
        assert!(
            doc.serialize() == original.serialize(),
            "NUL changed the document"
        );
    }

    let mut inserted = parse_ok(b"A=1\n");
    let before_insert = inserted.serialize();
    assert!(
        matches!(
            insert_assignment(&mut inserted, "K", " padded ", ConversionPolicy::Reject),
            Err(EditError::NeedsConversion(_))
        ),
        "insert must reject edge whitespace"
    );
    assert!(
        inserted.serialize() == before_insert,
        "rejected insert changed the document"
    );
    let index = live_count(&inserted);
    insert_assignment(
        &mut inserted,
        "K",
        &format!(" padded {SENTINEL} "),
        ConversionPolicy::ConvertToDouble,
    )
    .expect("insert with conversion");
    assert_displayed(&inserted, index, &format!(" padded {SENTINEL} "), "insert");

    let mut unchanged = parse_ok(b"A='x y'\n");
    let node_id = live_node(&unchanged, 0).id();
    let before = unchanged.serialize();
    for policy in [ConversionPolicy::Reject, ConversionPolicy::ConvertToDouble] {
        assert!(
            matches!(
                set_value(&mut unchanged, node_id, "x y", policy),
                Ok(SetValueOutcome::Unchanged)
            ),
            "same displayed value must be unchanged"
        );
    }
    assert!(
        unchanged.serialize() == before,
        "unchanged outcome altered bytes"
    );
    assert!(
        live_node(&unchanged, 0).replacement().is_none(),
        "unchanged outcome recorded a replacement"
    );

    let context = EncodeContext {
        dominant: LineTerminator::Lf,
        is_multiline: false,
    };
    match encode(QuoteStyle::Single, &format!("it's {SENTINEL}"), context) {
        Err(needs) => {
            assert!(needs.to == QuoteStyle::Double, "codec: conversion target");
            assert!(
                needs.reason == ConversionReason::ContainsQuote,
                "codec: reason"
            );
        }
        Ok(_) => panic!("codec: single quote must be rejected"),
    }
    let encoded = encode(QuoteStyle::Double, SENTINEL, context).expect("double encodes");
    assert!(
        decode(QuoteStyle::Double, &encoded) == SENTINEL,
        "codec: double round trip"
    );
}

/// Item 6: quotes, terminators, a missing final newline and a BOM survive edits.
#[test]
fn quotes_terminators_and_bom_survive_edits_elsewhere() {
    let source = "# head\r\nSINGLE='one'\nDOUBLE=\"two\"\r\nMULTI=\"a\nb\"\r\nEDIT=old\nTAIL=z";
    let original = parse_ok(source.as_bytes());
    let edited = 4;
    let node_id = live_node(&original, edited).id();
    let mut doc = original.clone();
    set_value(
        &mut doc,
        node_id,
        &format!("é世😀 {SENTINEL}"),
        ConversionPolicy::Reject,
    )
    .expect("edit elsewhere");
    assert_untouched_identical(&original, &doc, edited, "terminators");

    let terminators = [
        Some(LineTerminator::CrLf),
        Some(LineTerminator::Lf),
        Some(LineTerminator::CrLf),
        Some(LineTerminator::CrLf),
        Some(LineTerminator::Lf),
        None,
    ];
    for (index, expected) in terminators.into_iter().enumerate() {
        assert!(
            live_node(&doc, index).terminator() == expected,
            "terminators: node {index}"
        );
    }
    assert!(
        assignment(&doc, 1).quote == QuoteStyle::Single,
        "terminators: single quote style"
    );
    assert!(
        assignment(&doc, 2).quote == QuoteStyle::Double,
        "terminators: double quote style"
    );
    let multi = assignment(&doc, 3);
    assert!(
        multi.quote == QuoteStyle::Double && multi.is_multiline,
        "terminators: multiline style"
    );
    let single_text = node_text(&doc, 1);
    assert!(
        single_text.starts_with("SINGLE='") && single_text.ends_with("'\n"),
        "terminators: single delimiters"
    );
    let double_text = node_text(&doc, 2);
    assert!(
        double_text.starts_with("DOUBLE=\"") && double_text.ends_with("\"\r\n"),
        "terminators: double delimiters"
    );
    let multi_text = node_text(&doc, 3);
    assert!(
        multi_text.starts_with("MULTI=\"") && multi_text.ends_with("\"\r\n"),
        "terminators: multiline delimiters"
    );
    for (index, value) in [(1, "one"), (2, "two"), (3, "a\nb"), (5, "z")] {
        assert_displayed(&doc, index, value, "terminators");
    }
    let out = doc.serialize();
    assert!(
        !out.ends_with(b"\n") && !out.ends_with(b"\r"),
        "terminators: final newline was added"
    );

    let mut bom_source = BOM.to_vec();
    bom_source.extend_from_slice("A=1\r\nB='é世'\r\nC=\"x\"".as_bytes());
    let bom_original = parse_ok(&bom_source);
    assert_eq!(bom_original.body_start(), BOM.len(), "bom: body start");
    assert!(bom_original.serialize() == bom_source, "bom: round trip");
    let first_id = live_node(&bom_original, 0).id();
    let mut bom_doc = bom_original.clone();
    set_value(
        &mut bom_doc,
        first_id,
        &format!("é世😀 {SENTINEL}"),
        ConversionPolicy::Reject,
    )
    .expect("edit after bom");
    assert_untouched_identical(&bom_original, &bom_doc, 0, "bom");
    let bom_out = bom_doc.serialize();
    assert!(bom_out.starts_with(BOM), "bom: prefix lost");
    assert_eq!(bom_doc.body_start(), BOM.len(), "bom: shifted body start");
    let (first_start, _) = serialized_span(&bom_doc, 0);
    assert_eq!(first_start, BOM.len(), "bom: first node offset");
    for index in 0..live_count(&bom_doc) {
        let (start, end) = serialized_span(&bom_doc, index);
        let expected = bom_doc
            .current_bytes(live_node(&bom_doc, index))
            .expect("node bytes");
        assert!(
            bom_out.get(start..end) == Some(expected),
            "bom: node {index} span"
        );
        assert!(
            std::str::from_utf8(bom_out.get(start..end).expect("span")).is_ok(),
            "bom: node {index} not on a char boundary"
        );
    }
    assert_displayed(&bom_doc, 1, "é世", "bom");
    assert_displayed(&bom_doc, 2, "x", "bom");
}

/// Item 7: raw nodes and partial parses are never dropped or repaired.
#[test]
fn raw_nodes_and_partial_parses_survive_history_edits() {
    let source = "A=1\nKEY: value\ncat <<EOF\nbody\nB=2\n";
    let mut history = EditHistory::new(parse_ok(source.as_bytes())).expect("history");
    let original = history.document().serialize();
    let raw_before = raw_bytes(history.document());
    assert!(!raw_before.is_empty(), "raw: fixture has no raw nodes");
    let a_id = live_node(history.document(), 0).id();

    history
        .apply(EditRequest::SetValue {
            node_id: a_id,
            value: Redacted::new(SENTINEL),
            policy: ConversionPolicy::Reject,
        })
        .expect("edit before raw nodes");
    assert!(
        raw_bytes(history.document()) == raw_before,
        "raw: edit changed raw nodes"
    );

    assert!(history.undo().expect("undo edit"), "raw: undo");
    assert!(
        history.document().serialize() == original,
        "raw: undo bytes"
    );
    assert!(
        raw_bytes(history.document()) == raw_before,
        "raw: undo changed raw nodes"
    );

    assert!(history.redo().expect("redo edit"), "raw: redo");
    assert!(
        raw_bytes(history.document()) == raw_before,
        "raw: redo changed raw nodes"
    );
    assert_displayed(history.document(), 0, SENTINEL, "raw: redo value");

    let before_insert = history.document().serialize();
    history
        .apply(EditRequest::InsertAssignment {
            key: Redacted::new("C"),
            value: Redacted::new(SENTINEL),
            policy: ConversionPolicy::Reject,
        })
        .expect("insert after raw nodes");
    let after_insert = history.document().serialize();
    assert!(
        raw_bytes(history.document()) == raw_before,
        "raw: insertion changed raw nodes"
    );
    assert_displayed(
        history.document(),
        live_count(history.document()) - 1,
        SENTINEL,
        "raw: inserted value",
    );
    assert!(history.undo().expect("undo insert"), "raw: undo insert");
    assert!(
        history.document().serialize() == before_insert,
        "raw: undo insert bytes"
    );
    assert!(
        raw_bytes(history.document()) == raw_before,
        "raw: undo insert changed raw nodes"
    );
    assert!(history.redo().expect("redo insert"), "raw: redo insert");
    assert!(
        history.document().serialize() == after_insert,
        "raw: redo insert bytes"
    );
    assert!(
        raw_bytes(history.document()) == raw_before,
        "raw: redo insert changed raw nodes"
    );

    let partial = "FIRST=1\nA=\"x\nB=1\nD=2";
    let mut history = EditHistory::new(parse_ok(partial.as_bytes())).expect("partial history");
    assert_eq!(
        history
            .document()
            .unclosed_quote_line()
            .map(|line| line.get()),
        Some(2),
        "partial: unclosed line"
    );
    let raw_before = raw_bytes(history.document());
    assert!(!raw_before.is_empty(), "partial: no raw nodes");
    let first_id = live_node(history.document(), 0).id();
    history
        .apply(EditRequest::SetValue {
            node_id: first_id,
            value: Redacted::new(SENTINEL),
            policy: ConversionPolicy::Reject,
        })
        .expect("edit before the partial error");
    assert_eq!(
        history
            .document()
            .unclosed_quote_line()
            .map(|line| line.get()),
        Some(2),
        "partial: edit repaired the unclosed line"
    );
    assert!(
        raw_bytes(history.document()) == raw_before,
        "partial: edit changed raw nodes"
    );

    let raw_id = history
        .document()
        .nodes()
        .iter()
        .find(|node| matches!(node.kind(), NodeKind::Raw))
        .expect("raw node")
        .id();
    let mut probe = history.document().clone();
    let probe_before = probe.serialize();
    assert!(
        set_value(&mut probe, raw_id, "x", ConversionPolicy::ConvertToDouble)
            == Err(EditError::NotAnAssignment),
        "partial: raw node accepted an edit"
    );
    assert!(
        probe.serialize() == probe_before,
        "partial: refused edit changed bytes"
    );
    assert!(
        raw_bytes(&probe) == raw_before,
        "partial: refused edit repaired raw nodes"
    );

    let before_attempt = history.document().serialize();
    let result = history.apply(EditRequest::InsertAssignment {
        key: Redacted::new("NEW"),
        value: Redacted::new(SENTINEL),
        policy: ConversionPolicy::Reject,
    });
    assert!(
        result == Err(EditError::UnclosedQuote),
        "partial: append must be refused"
    );
    assert!(
        history.document().serialize() == before_attempt,
        "partial: refused append changed bytes"
    );
    assert_eq!(
        history
            .document()
            .unclosed_quote_line()
            .map(|line| line.get()),
        Some(2),
        "partial: refused append repaired the error"
    );

    assert!(history.undo().expect("undo partial edit"), "partial: undo");
    assert!(
        raw_bytes(history.document()) == raw_before,
        "partial: undo changed raw nodes"
    );
    assert_eq!(
        history
            .document()
            .unclosed_quote_line()
            .map(|line| line.get()),
        Some(2),
        "partial: undo repaired the error"
    );
    assert!(history.redo().expect("redo partial edit"), "partial: redo");
    assert!(
        raw_bytes(history.document()) == raw_before,
        "partial: redo changed raw nodes"
    );
    assert_eq!(
        history
            .document()
            .unclosed_quote_line()
            .map(|line| line.get()),
        Some(2),
        "partial: redo repaired the error"
    );
}
