# NOCA audit receipt v1

An experimental, offline bridge for **James → R.A.I.N. Research Commons**. It is
separate from the unchanged, pinned `agent-interop/v1` contract. It does not
install, connect to, schedule or control NOCA, OpenShell, any machine or model.

[NVIDIA NOCA](https://github.com/NVIDIA/NOCA) is an Apache-2.0 toolkit for
studying model-based computer use in isolated environments. The source format
here is the inner event-page object within the NOCA Python agent's
`events --after ... --limit ...` command, as documented in its
[Audit traces guide](https://github.com/NVIDIA/NOCA/blob/0807956d52a0da2664259973ceb5d1e9122dd00f/agent/docs/guides/budgets-and-audit.md)
and implemented in its
[CLI](https://github.com/NVIDIA/NOCA/blob/0807956d52a0da2664259973ceb5d1e9122dd00f/agent/src/noca_agent/cli.py)
and
[store](https://github.com/NVIDIA/NOCA/blob/0807956d52a0da2664259973ceb5d1e9122dd00f/agent/src/noca_agent/store.py).
The parser reference identifies these source files, not the exporter or the
runtime that produced any imported page. No upstream code or weights are
bundled.

## Try it without NOCA

The bundled fixtures are **invented synthetic data**, not NVIDIA traces,
model outputs, or evidence of a real task. Each repository contains identical
fixture bytes. The James core test compares its actual exporter to the
expected receipt; the Lab checks the same receipt's schema, digest and counts.

1. Open the Lab page in a James development build. Under **Lab Evidence**, open
   **NOCA audit receipt (offline)** and paste the text from
   [synthetic-events.json](fixtures/synthetic-events.json).
2. Select **Summarize locally** then inspect and copy the count-only receipt.
   This clears the editor's raw input. Nothing is sent to the Lab or a model.
3. In the Lab's **Research Commons → NOCA Audit**, paste or choose the receipt
   JSON. The synthetic example button demonstrates the same schema without
   James. The desk is in-memory and clears on leaving; it does not update
   the scientific ledger.

The headless James example exposes the identical offline exporter, without
   requiring the desktop UI:

```sh
cargo run --locked -p james-lab --example noca_audit \
    < docs/interop/noca-audit-v1/fixtures/synthetic-events.json
```

## Future authorized live study

Only if an operator has separately configured NOCA in a disposable isolated
workspace and approved its model, explicit task, permissions and total
budget, export one event page using its documented local agent CLI. Do not
enable blanket tool approval or connect the agent to a personal device.
The CLI prints an outer JSON object with `command`, `task_id`, `ok` and
(`data` on success, `error` on failure). For an export with
`command: "events"` and `ok: true`, extract only the `data` object
(`{"events":[...]}`) to a local JSON file or paste that object in James.
Do not import the entire CLI response or a failed response. The strict
page parser intentionally rejects the outer envelope. The receipt's
source byte count and SHA-256 describe the exact extracted page bytes,
not the original CLI stdout. The operator chooses whether to review or
share the summary. The bridge has no execution capability.

NOCA audit pages can contain private text even when structured credentials are
redacted. The raw input is limited to 1 MiB and 1,000 events. Only reported
sequence bounds, byte count, SHA-256 and category counts are retained.
Imported receipts are limited to 16 KiB and checked locally. Unknown event
categories are counted, not interpreted. No prompts, identifiers, arguments,
images, results, commands or free-form strings are exported. Hashes can link
a receipt to its original, so it is **not** anonymous or necessarily safe to
share outside the authorized workspace.

The sequence is global to NOCA's event store; gaps are not evidence of missing
events. A page cannot establish total model requests, costs, successful
execution, approval compliance, completeness or task success. Self-consistent
SHA-256 detects accidental inconsistency, not authenticity. Every receipt
says `"coverage": "page-only-unverified"` and
`"authorizes_execution": false`. The Lab never passes the receipt to a model
or registers it as a scientific result. A separately approved, independently
scored live pilot is still required before capability or effectiveness claims.

## Data contract

Exact schema `rain-noca-audit-summary/v1`, source format `noca-agent/events`,
reference commit, source SHA-256 and byte length, observed event count, first
and last reported sequence (both null on an empty page), ten closed category
counts, coverage, execution authorization and receipt SHA-256. All counts are
nonnegative safe integers; their sum equals the page's event count. The receipt
digest uses the shared canonical JSON convention over every field except
`sha256`, as in [agent-interop/v1](../agent-interop-v1/README.md). Never silently
reinterpret old records or change the pinned v1 interop manifest.
