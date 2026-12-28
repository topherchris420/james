//! Offline, count-only import of the `data` object from a NOCA events response.
//! This is a research receipt, never a command, task approval or proof of success.
//! No provider, subprocess, network, file, environment or model access.

use crate::LabError;
use james_interop::canonical;
use serde_json::{Value, json};

pub const MAX_PAGE_BYTES: usize = 1024 * 1024;
const MAX_SAFE: u64 = 9_007_199_254_740_991;
const MAX_EVENTS: usize = 1000;
const PARSER_REFERENCE: &str = "0807956d52a0da2664259973ceb5d1e9122dd00f";
const CATEGORIES: [(&str, &str); 8] = [
    ("model_request", "model_requests"),
    ("model_response", "model_responses"),
    ("model_error", "model_errors"),
    ("model_retry", "model_retries"),
    ("tool_started", "tools_started"),
    ("tool_finished", "tools_finished"),
    ("tool_error", "tool_errors"),
    ("tool_validation_error", "tool_validation_errors"),
];

/// A generic error deliberately excludes untrusted content and parser offsets.
fn invalid() -> LabError {
    LabError("Not a bounded NOCA event page with strictly increasing sequence numbers.".into())
}

/// Summarize only the closed event categories in one exported page. Other
/// categories are counted, not interpreted. NOCA uses a global sequence across
/// tasks, so gaps neither prove loss nor establish completeness.
pub fn summarize(bytes: &[u8]) -> Result<Value, LabError> {
    if bytes.is_empty() || bytes.len() > MAX_PAGE_BYTES {
        return Err(LabError(
            "NOCA event page must be between 1 byte and 1 MiB.".into(),
        ));
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let outer = value
        .as_object()
        .filter(|map| map.len() == 1)
        .ok_or_else(invalid)?;
    let events = outer
        .get("events")
        .and_then(Value::as_array)
        .filter(|events| events.len() <= MAX_EVENTS)
        .ok_or_else(invalid)?;
    let mut counts = [0_u64; 10];
    let mut first = None;
    let mut last = None;
    for event in events {
        let object = event
            .as_object()
            .filter(|map| map.len() == 3)
            .ok_or_else(invalid)?;
        let seq = object
            .get("seq")
            .and_then(Value::as_u64)
            .filter(|seq| *seq > 0 && *seq <= MAX_SAFE && last.is_none_or(|prior| prior < *seq))
            .ok_or_else(invalid)?;
        let kind = object
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(invalid)?;
        let data = object
            .get("data")
            .and_then(Value::as_object)
            .ok_or_else(invalid)?;
        let index = if kind == "audit" {
            let audit_event = data
                .get("event")
                .and_then(Value::as_str)
                .ok_or_else(invalid)?;
            CATEGORIES
                .iter()
                .position(|(name, _)| *name == audit_event)
                .unwrap_or(8)
        } else {
            9
        };
        counts[index] += 1;
        first.get_or_insert(seq);
        last = Some(seq);
    }
    let mut categorized = serde_json::Map::new();
    for (i, (_, key)) in CATEGORIES.iter().enumerate() {
        categorized.insert((*key).into(), json!(counts[i]));
    }
    categorized.insert("other_audit".into(), json!(counts[8]));
    categorized.insert("non_audit".into(), json!(counts[9]));
    canonical::seal(json!({
        "schema": "rain-noca-audit-summary/v1",
        "source_format": "noca-agent/events",
        "parser_reference": PARSER_REFERENCE,
        "source_sha256": canonical::sha256_hex(bytes),
        "source_bytes": bytes.len(),
        "event_count": events.len(),
        "first_seq": first,
        "last_seq": last,
        "counts": categorized,
        "coverage": "page-only-unverified",
        "authorizes_execution": false
    }))
    .map_err(|_| invalid())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PAGE: &[u8] =
        include_bytes!("../../../docs/interop/noca-audit-v1/fixtures/synthetic-events.json");
    const SUMMARY: &str =
        include_str!("../../../docs/interop/noca-audit-v1/fixtures/synthetic-summary.json");

    #[test]
    fn golden_receipt_and_no_payload_leak() {
        let result = summarize(PAGE).unwrap();
        assert_eq!(result, serde_json::from_str::<Value>(SUMMARY).unwrap());
        assert!(canonical::verify_sealed(&result));
        assert_eq!(result["counts"]["other_audit"], 1);
        assert!(!result.to_string().contains("SYNTHETIC_PRIVATE_PAYLOAD"));
        assert_eq!(result["authorizes_execution"], false);
    }

    #[test]
    fn upstream_envelope_requires_explicit_data_extraction() {
        let page: Value = serde_json::from_slice(PAGE).unwrap();
        let envelope = json!({
            "command": "events", "task_id": "SYNTHETIC-TASK", "ok": true, "data": page
        });
        assert!(summarize(envelope.to_string().as_bytes()).is_err());
        let extracted = serde_json::to_vec(&envelope["data"]).unwrap();
        let receipt = summarize(&extracted).unwrap();
        let golden = summarize(PAGE).unwrap();
        assert_eq!(receipt["counts"], golden["counts"]);
        assert_eq!(receipt["source_bytes"], extracted.len());
        assert_eq!(receipt["source_sha256"], canonical::sha256_hex(&extracted));
        assert!(!receipt.to_string().contains("SYNTHETIC-TASK"));
        assert_eq!(receipt["authorizes_execution"], false);
    }

    #[test]
    fn sequence_gaps_allowed_duplicate_reversed_and_unsafe_rejected() {
        for value in [
            json!({"events":[{"seq":1,"kind":"audit","data":{"event":"tool_started"}},{"seq":1,"kind":"audit","data":{"event":"tool_finished"}}]}),
            json!({"events":[{"seq":2,"kind":"audit","data":{"event":"tool_started"}},{"seq":1,"kind":"audit","data":{"event":"tool_finished"}}]}),
            json!({"events":[{"seq":9007199254740992_u64,"kind":"audit","data":{"event":"tool_started"}}]}),
            json!({"events":[{"seq":1,"kind":"audit","data":{}}]}),
            json!({"events":[],"unexpected":"data"}),
        ] {
            assert!(summarize(value.to_string().as_bytes()).is_err());
        }
        assert_eq!(
            summarize(b"{\"events\":[]}").unwrap()["first_seq"],
            Value::Null
        );
    }

    #[test]
    fn bounded_input_and_unknown_categories_do_not_become_success() {
        assert!(summarize(&vec![b' '; MAX_PAGE_BYTES + 1]).is_err());
        let too_many = json!({"events": (1..=1001).map(|i| json!({"seq":i,"kind":"task","data":{}})).collect::<Vec<_>>()});
        assert!(summarize(too_many.to_string().as_bytes()).is_err());
        let r =
            summarize(br#"{"events":[{"seq":3,"kind":"succeeded","data":{"result":"verified"}}]}"#)
                .unwrap();
        assert_eq!(r["counts"]["non_audit"], 1);
        assert_eq!(r["coverage"], "page-only-unverified");
        assert_eq!(r["authorizes_execution"], false);
        assert!(!r.to_string().contains("succeeded"));
    }
}
