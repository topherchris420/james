# James architecture

Status: Phase 1 design, 2026-10-11. James is an original open-source Rust desktop assistant. Reference research informs functional requirements; it does not supply source code, assets, naming, or interfaces.

## Implementation boundary

The Phase 1 implementation is a small `james-core` Rust policy and action-lifecycle prototype plus an in-memory [run supervisor](SUPERVISION.md). Its scope is immutable reviewed invocations, grants bound to one in-memory action generation and run, fail-closed recovery transitions, non-copyable run-bound budgets, and action-state contracts. The supervisor now assigns ephemeral action IDs, owns shared quotas, traces state changes, and requires a caller-supplied intent callback before dispatch. **Durable identity**, task scheduling, real resource enforcement, and committed journaling remain future work. See [VALIDATION.md](VALIDATION.md) for the actual checked behavior and limits.

Since then the desktop, streamed inference adapters for LM Studio, Ollama, llama.cpp and other OpenAI-compatible servers, and the `james-loopback` transport (ADR 008) have shipped as a developer preview; [VALIDATION.md](VALIDATION.md) records what was checked. The SQLite store, general-purpose MCP client, OS sandbox, and multi-agent runtime below remain **proposed later work**. A type, interface, or passing unit test is not proof that those integrations exist or enforce their intended boundary.

**Team note (2026-11-16; released in 0.4.0-preview.6).** A bounded multi-assistant runtime now exists in `james-agents`, with a durable journal; see ADR 009 and [TEAM.md](TEAM.md). The general MCP extension host, SQLite store, OS sandbox and external model adapters remain proposed.

**0.4.0 note (2026-10-12).** The shipped desktop uses eframe/egui with AccessKit, plain threads and channels rather than Tokio, a JSON session file written atomically with owner-only permissions rather than SQLite, and a synced JSON intent record as its one-action gate. Those are deliberate simplifications for a single-user, one-action-at-a-time desktop; the Tokio supervisor and SQLite journal below are still the plan if James grows multi-step tools. See [END_USER_READINESS.md](END_USER_READINESS.md) for what is verified.

## Desktop connection and session lifecycle (unreleased)

`startup::Desktop` acquires a per-profile lock before opening the session,
reading the action record or starting application services. It retains the
handle until after the application drops. An empty sibling file stays stable
when the session is atomically replaced or the user clears data. Unix uses
nonblocking advisory `flock` and Windows opens the file without sharing.
Contention offers a retry without reading or saving stale state. Older
versions and programs that ignore this protocol can still modify the folder.

`connection.rs` owns the editor, discovery results, model information and
greeting shared by setup and Settings. Editing is provisional. A scan of
the three fixed loopback endpoints or one custom port returns one ordered
outcome per candidate. Only an unconfigured client may automatically
choose a model. The picker excludes known remote models from that choice.
Server metadata can be missing or inaccurate, so this is a warning system,
not a guarantee of local inference.

- The provider, port and model ID identify a selection. Changing it clears
  verification and pending proposals. One bounded capability probe runs at
  a time. On completion, stale results are discarded and only the latest
  selection is checked.
- The greeting has a dedicated two-message request. It bypasses chat
  assembly, document and screenshot selection, history and request evidence.
- A worker registers each connected socket with Stop. The worker queue holds
  at most 64 events and the UI handles at most 128 per frame before requesting
  a repaint. Closing drops the receiver before joining native helpers to
  release blocked senders. Server-side cancellation remains provider-specific.

## ADR 001: Rust application and Rust-rendered desktop

Proposed decision: use eframe/egui for the Phase 2 desktop. The UI submits typed commands and renders events; it owns no execution permissions. Eframe supports native application startup, graphics backends, and AccessKit integration. Native OS widgets and complete accessibility are separate claims requiring platform testing. [Official eframe documentation](https://docs.rs/eframe/latest/eframe/).

Iced remains a credible alternative: its message/update/view composition and async tasks fit the same runtime boundary. Its merits should be assessed with a representative conversation, approval, and task-timeline prototype. [Official iced documentation](https://docs.rs/iced/latest/iced/).

Tauri uses a Rust core with OS WebViews rendering web content. It is suitable when a Rust backend meets the product requirement, but the proposed James UI interpretation is Rust-rendered. No framework performance ranking is asserted. [Official Tauri process model](https://v2.tauri.app/concept/process-model/).

## ADR 002: Separate domain contracts from integrations

Keep the initial prototype small. Expand only when a working vertical slice needs a boundary; the following is the intended eventual workspace, not the current crate inventory.

| Boundary | Responsibility | Must not own |
| --- | --- | --- |
| `james-core` | Task/action identities, reviewed invocations, grants, transitions, budgets, event contracts | UI, provider credentials, arbitrary I/O |
| `james-runtime` | Supervisor, task graph, deadlines, workers, cancellation, dispatch | UI-driven permission bypasses |
| `james-models` | Provider adapters, discovery, streaming, capability profiles | Tool authorization |
| `james-policy` if extracted | Resource-scoped policy and concrete authorization decisions | Model-generated permissions |
| `james-tools` | Constrained built-ins and MCP client adapters | Implicit grant expansion |
| `james-gate` (exists, ADR 011) | Reading plain requests into one action; the host's own risk cautions and refusals | Authorization, dispatch, model calls |
| `james-store` | Schema migrations, durable journal, snapshots, retention, export | Direct extension access to the database |
| `james-desktop` | Native window, conversation, settings, approvals, execution timeline | Blocking inference or database work |
| `james-cli` | Diagnostics and benchmark harness using shared contracts | A second policy implementation |

Proposed runtime: a Tokio supervisor owns mutable execution state. Bounded channels carry commands and events; streaming updates are coalesced without losing the authoritative outcome. Blocking filesystem work, database work, and model calls stay off the UI thread. Cancellation tokens propagate intent, while adapters separately verify whether work actually stopped. [Tokio channels](https://tokio.rs/tokio/tutorial/channels), [CancellationToken documentation](https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html).

## ADR 003: External inference first

Proposed first adapters are Ollama's native API and OpenAI-compatible HTTP profiles for LM Studio and llama.cpp server. This keeps GPU dependencies and model lifecycle out of James's first desktop slice. Rust-native describes James, not every optional external inference engine. [Ollama API](https://docs.ollama.com/api/introduction), [LM Studio compatibility](https://lmstudio.ai/docs/developer/openai-compat), [llama.cpp server](https://github.com/ggml-org/llama.cpp/tree/master/tools/server).

Compatibility is a tested provider/model profile. Track streaming framing, structured output, tool calls, images, context limits, usage accounting, and cancellation independently. Unsupported tool calls disable autonomous tools. Never silently change providers, send prompts to a fallback cloud service, or start a model download.

**Endpoint locality is different from inference locality.** Ollama documents cloud models used through a local server. A loopback URL alone cannot prove that prompts remain on the device. James must display both endpoint location and verified/declared/unknown inference locality. A strict local-only claim requires a verified backend configuration and tested network enforcement; James's own connection allowlist cannot stop another process from relaying data.

## ADR 004: Authorization belongs to the supervisor

Models propose actions; the supervisor validates and authorizes the concrete invocation immediately before dispatch. Review and execution must refer to the same immutable invocation. Grants bind to its run, action identity, revision, operation, resources, and lifetime. Editing arguments or expanding scope invalidates prior review. Restart invalidates transient grants; unresolved dispatches require reconciliation.

Proposed resource scopes include canonical workspace paths, network origins, tool/extension identity, provider destination, usage count, and expiry. Delegating to a worker cannot expand authority. Cancellation, revocation, or a changed policy revision must be checked again before the side-effect boundary.

Built-in file tools need explicit handling for traversal, symlinks, Windows reparse points, and races between checking and opening a file. An arbitrary subprocess inherits capabilities from the OS; validating its submitted arguments cannot constrain everything it might do afterward.

## ADR 005: Extensibility without overstating isolation

The development build has one specialized [Freefall client](FREEFALL.md).
The desktop worker uses the IPv4-only option of `james-loopback` and an
explicit port. Two fixed read operations return a transient preview.
Selecting items adds ordinary draft attachments. A separate live session
polls observations only after area and goal confirmation. The capture
worker validates image geometry and crops before PNG encoding. The model
worker gets a single crop and goal. Each has its own abort handles and
bounded channel. A redirect drops both receivers. Pending observations
replace one another, while the displayed mark stays with the image it
came from. No model output can invoke MCP or desktop control. An explicit
Windows handoff uses the person's goal and a fresh primary-screen job.
Cancellation drops the goal along with that job.

Proposed extensions use an MCP client boundary and supervised processes or authenticated remote endpoints. MCP tool metadata and output are untrusted inputs. Validate schemas, bound message sizes, apply deadlines, disambiguate tools with James-controlled server identity, and authorize data disclosure and tool calls. MCP itself does not enforce an OS sandbox. [MCP specification](https://modelcontextprotocol.io/specification/2026-07-28), [Tool requirements](https://modelcontextprotocol.io/specification/2026-07-28/server/tools).

The current specification is `2026-07-28`; request metadata and discovery differ from older initialization-based versions. Use the official Rust SDK behind an adapter, pin releases, and test supported protocol versions rather than assuming one universal handshake. [Version changes](https://modelcontextprotocol.io/specification/2026-07-28/changelog), [Official Rust SDK](https://github.com/modelcontextprotocol/rust-sdk).

Proposed process supervision includes executable identity, a restricted environment, explicit working directory, bounded stdout/stderr, resource limits, and process-tree termination. Windows Job Objects help manage process groups and limits; they are not proof of filesystem or network isolation. Until platform sandboxing is implemented and tested, installed arbitrary local extensions are **trusted code**, visibly labeled as such. [Microsoft Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects).

James need not expose a network listener for the initial UI/runtime boundary. If a future worker uses IPC, authenticate the peer, limit message size, version the contracts, and restrict endpoint access. Remote extension connections require deliberate configuration, protected credentials, and validated destinations; redirects cannot bypass destination policy.

## ADR 006: Durable state and honest recovery

Proposed persistence: local SQLite with a single writer actor, short transactions, schema migrations, an append-only execution event journal, and reconstructible views. Use WAL only on suitable local storage. Monitor checkpoint progress and bounded retention. Use SQLite backup facilities for live backups. [SQLite WAL](https://www.sqlite.org/wal.html), [SQLite backup API](https://www.sqlite.org/backup.html).

Persist an action intent before dispatch and its outcome afterward. If James crashes after a side effect but before saving the result, the outcome is **unknown**, not failed or safe to retry. Reconcile using a remote operation identity, idempotency key, or observed artifact where supported. Otherwise stop for a concrete user decision. Do not promise exactly-once execution across arbitrary external systems.

Persist task transitions and approval invalidation atomically. On startup, identify interrupted work, invalidate transient approvals, and keep incomplete output visibly incomplete. Do not resume a destructive or externally visible action from a saved plan alone.

## ADR 007: Bounded coordination and transparency

Proposed agent coordination uses a supervisor-owned dependency graph with worker-count, depth, model-call, token, and deadline limits. Workers receive scoped context and permissions. They return structured status, evidence, artifacts, and uncertainty. No worker grants authority to another worker.

Use exclusive ownership or staged patches for shared artifacts, then reconcile conflicts centrally. Keep cancellation and budget accounting at the supervisor. Measure planner/worker/reviewer coordination against a single-agent baseline before treating extra workers as a benefit.

The user sees the selected provider/model, data destinations, action arguments, approval scope, task state, failures, and resumability. Show summaries and retained evidence; do not present private model reasoning as an execution audit.

## ADR 008: One loopback-only transport that James owns

Decision, 2026-10-12: every network request goes through `james-loopback`, a dependency-free HTTP/1.1 client written for James. Its only address input is a `u16` port; sockets are built from `Ipv4Addr::LOCALHOST`, falling back to `Ipv6Addr::LOCALHOST`. There is no URL type, hostname, DNS, TLS, proxy or redirect following, so "nothing leaves this computer" is a property of the type signature rather than of careful configuration. A general HTTP library would need every one of those features turned off and kept off.

Owning the socket also gives James an `AbortHandle` that shuts the connection down from another thread. Stop therefore ends a streaming reply on the wire, including during the wait for the first byte, instead of discarding text that keeps arriving. Whether the server then stops computing remains the server's behavior, and James does not claim otherwise.

The client deliberately implements only what loopback model and Lab servers need: one request per connection, `Content-Length`, chunked and until-close bodies, interim 1xx responses, and bounded header, line and body sizes with connect, idle and total timeouts. Compression and other transfer codings are refused by name rather than guessed at. The cost is owning a small HTTP parser; it is covered by socket fixtures that split messages at arbitrary byte boundaries. Remote providers, if ever added, would need a separate, visibly labelled transport and an explicit user opt-in, never a change to this crate.

## ADR 009: A step-driven team runtime over a hash-chained journal

Decision, 2026-11-16 (released in 0.4.0-preview.6): the Team (`james-agents`, [TEAM.md](TEAM.md)) implements ADR 004's and ADR 007's rules for multiple assistants, with three deliberate departures from the proposals above.

- **Journal, not SQLite.** State is a fold over an append-only JSON Lines file of canonical `agent-event/v1` records, each naming its predecessor's SHA-256 and flushed before it counts. A single writer, one record per change and full re-verification on open give ADR 006's intent-before-effect and honest recovery without a native database dependency, and the file is inspectable with a text editor. An unfinished last line is set aside; any other damage refuses to open. Content that must be forgettable (memory text, proposed file contents) lives in content-addressed files beside it.
- **Threads, not Tokio.** `Runtime::step` advances one task by one model call and the one action it names; the desktop drives it on a worker thread and cancels through a shared signal that cuts the loopback connection. Tests drive it directly and deterministically.
- **Approval binds to digests, not generations.** A file write becomes an `agent-approval/v1` request bound to the SHA-256 of the exact action and the file's previous content; the decision must carry the digest the person was shown, and the write is refused if the file changed. This is the same idea as `james-core`'s generation-bound `Approval`, made durable across restarts.

Delegation is bounded by depth, width, a carved-out step budget and a no-repeat rule on each chain, which removes the A→B→A wait that an unbounded "ask another bot" design allows. Interrupted work is reported and waits for the person, never replayed. The runtime does not sandbox anything: its limits are host code. Agents have no desktop-input action; ADR 004's single reviewed input path is unchanged.

## ADR 010: agent-interop/v1, a contract shared with the R.A.I.N. Lab

Decision, 2026-11-16 (released in 0.4.0-preview.6): James and Lop Nur Twin share one small versioned data contract ([`docs/interop/agent-interop-v1/`](interop/agent-interop-v1/README.md)) for identities, tasks, events, memory, approvals and three optional Lab routes, rather than a shared runtime or a third repository. Each repository vendors the directory byte for byte and pins the SHA-256 of its manifest; `james-interop` reproduces the Lab's canonical JSON (UTF-16 key order, ECMAScript number formatting) and is tested against golden fixtures the Lab's own code wrote. The Lab serves the routes only when its operator configures a token, only to loopback peers; `read` returns sealed evidence and `propose` queues for human review with `"authorizes_execution": false`. James refuses evidence whose digest does not recompute, keeps tokens in memory, and sends a proposal only after the person approves its digest. Neither system can control the other, and both run without it.

## ADR 011: The host reads plain requests and judges risk itself (`james-gate`)

Decision, 2026-12-15 (released in 0.4.0-preview.7): a small library crate, `james-gate`, holds the two judgements about reviewed input that the host makes without a model. It depends only on `james-platform`'s `Action`, `Key` and `Target` types, so the desktop, the Team or a future tool host can share one implementation.

- **Instant actions.** `instant::read` matches a short English grammar ("press enter", `type "hello"`, "click at 640, 400") before any model request and returns one `Action`, or a plain reason when the request is clearly instant but asks for an input James cannot send (a shortcut, a right or double click). Everything else returns `None` and goes to the model. The result enters the existing review path with `from_model: false`; no new input path, permission or dispatch exists. Effects: the commonest requests take no model call, no network and no vision model, and a dictated "press enter" becomes reviewable in milliseconds.
- **Risk rules.** `risk::cautions` turns the exact action and the target window's program name and title into plain sentences for the review card (terminal, messaging, payment, sending, sign-in, File Explorer, destructive shell text, payment card numbers). `risk::refusal_from_model` is the one outright refusal: a model's proposal to type a destructive shell command never reaches review. Window titles are untrusted app text and can only add cautions.

The idea comes from Freefall's instant commands and safety gate (see [PROVENANCE.md](../PROVENANCE.md)), adapted to James's rule that every input is reviewed: Freefall's gate decides whether to *ask*; James always asks, so its gate decides what to *say*. Deliberately not adopted: Freefall's autonomous multi-step loop, background and drive modes, cloud planner and decision models, a model-scored risk threshold that can allow an action, and its broader command grammar (drag, scroll, chords, open app), each of which would need new input kinds with their own Windows validation. Cautions are heuristics on names and text; they cannot see what a click will hit, and the review card says so.

## Data privacy and release gates

Proposed defaults: no analytics upload, no cloud fallback, no automatic workspace indexing, and no automatic extension installation. Explain retention; let users export and delete conversations, tasks, and indexed artifacts. Store provider secrets in an OS credential facility, keep secrets out of journals, and redact diagnostic exports. A plain SQLite database is not encryption at rest, and redaction requires tests.

Before a desktop release, verify the whole UI-to-policy-to-provider/tool-to-store path, keyboard and assistive-technology behavior, cancellation, crash recovery, and platform-specific path handling. Publish supported combinations and known limitations. Comparative claims are gated by the protocol in [BENCHMARKS.md](BENCHMARKS.md); no superiority result is established by this design.

## Proposed execution path

```mermaid
flowchart LR
    UI[James Rust desktop] -->|typed command| SUP[Tokio supervisor]
    SUP -->|inference request| MODEL[Provider adapter]
    MODEL -->|untrusted proposal| SUP
    SUP --> REVIEW[Concrete policy and review]
    REVIEW -->|authorized invocation| JOURNAL[Durable intent journal]
    JOURNAL --> TOOL[Constrained tool adapter]
    TOOL -->|observed outcome| SUP
    SUP -->|outcome and state| JOURNAL
    SUP -->|events| UI
    SUP -->|scoped task| WORKER[Bounded workers]
    WORKER -->|result with provenance| SUP
```

This is the later host integration. Phase 1 implements only in-memory policy/action/budget/supervisor contracts, not a durable host journal or executor.

```mermaid
stateDiagram-v2
    [*] --> Proposed
    Proposed --> AwaitingApproval: review required
    Proposed --> Ready: enabled workspace read
    Proposed --> Denied: tools disabled
    AwaitingApproval --> Ready: matching live consent
    AwaitingApproval --> Denied: user denial
    Ready --> Proposed: policy changes or recovery
    Ready --> AwaitingApproval: consent expires
    Ready --> Running: reserve budget and consume consent
    Running --> CancellationRequested: stop requested
    Running --> NeedsReconciliation: interrupted
    CancellationRequested --> NeedsReconciliation: interrupted
    Running --> Succeeded: verified result
    Running --> Failed: verified result
    CancellationRequested --> Succeeded: committed result
    CancellationRequested --> Failed: verified result
    CancellationRequested --> Cancelled: confirmed cancellation
    NeedsReconciliation --> Succeeded: external reconciliation
    NeedsReconciliation --> Failed: external reconciliation
```

Pre-dispatch states can also cancel. Recovery returns waiting/ready actions to Proposed and revokes issued consent. No state transition retries an unresolved side effect; the host must journal and enforce this behavior against real executors.
