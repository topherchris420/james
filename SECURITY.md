# Security scope

James 0.4.0 is an unsigned **developer preview**, not an OS sandbox. It talks to local model servers and an optional local Lab, captures the screen when asked, listens and speaks, and on Windows can send one reviewed click, key or piece of typing at a time. This page states what protects each of those and where the protection ends. The design rule throughout: intelligence may propose, evidence must be checked, and authority stays with the person.

## Network

Model, Lab, Freefall and Shepherd requests go through `james-loopback`, whose only address input is a port. It connects to `127.0.0.1` or `::1` and cannot express another destination; these paths use no DNS, proxy, TLS or redirect following. Header, line and body sizes are bounded, connections have connect, idle and total timeouts, and Stop shuts the socket down from the UI thread. Optional Google Cloud Text-to-Speech uses a separate platform-helper path to contact Google, as described below. James has no telemetry, crash upload or automatic update check.

A loopback endpoint does not authenticate the process behind it, and it does not prove inference stays on this computer. Ollama, for one, can relay a model to its cloud service. James reads what the server reports: models it marks as remote are labelled "runs elsewhere", warned about before use, and never chosen automatically, but a server can relay without saying so. Use model apps you trust. Authenticated model servers are not supported. The optional Google speech API key is stored in local session settings without encryption.

**Find my model server** sends one model-list request to each of ports 1234, 11434 and 8080, only when the person presses it, and accepts only a well-formed model list. **Check what this model can do** reads the server's own capability endpoints, each bounded to five seconds and 1 MiB. Neither ever installs, starts, loads or downloads anything.

### Optional Freefall reads

The [Freefall panel](docs/FREEFALL.md) sends a bearer token only to
`127.0.0.1` on the chosen port. The token can grant screen and input access
to another client. A listener can impersonate the server, so confirm it is
the intended process first. James keeps the token in process memory and
excludes it from saved settings, error details and model requests. Clearing
the field does not guarantee erasure from memory or revoke the token.

James requests only tasks or, after separate confirmation, an observation.
Freefall can begin continuous capture in response. Stop and Forget in James
do not end Freefall's own capture. Review the whole frame for sensitive data,
including other visible tasks. Only selected items are staged as untrusted
chat attachments. Freefall frames never become James input targets. Freefall
and the selected model server have their own storage and network policies.

A separate **Start live guide** confirmation allows repeated observations and
automatic model requests for the selected image area. Sessions end after
three minutes including pauses and allow at most 40 model requests. James
rejects known remote models and sends neither task metadata nor chat history.
A crop limits the pixels sent to the model. It does not constrain Freefall
capture or follow a particular window. A source switch with the same
dimensions, mode and rising sequence may be invisible. Keep sensitive
material and James itself outside the area. No hint, mark or Freefall frame
can enter the input pipeline. An explicit Windows handoff closes the guide,
takes a new primary capture and uses the normal reviewed proposal path.

### Optional Shepherd coordination

When explicitly connected, the Shepherd page makes only `GET /workspace/landscape` calls to a user-chosen **local port** using the existing loopback-only client. It does not provide model or MCP access to the hub, and it never starts agents, modifies work claims, or sends announcements. A 512 KiB response limit, timeout, JSON validation and visible staleness/error reporting constrain the read. Coordination text is displayed as untrusted agent assertions; it is not added to model prompts or computer-input proposals.

The hub's **TEAM_TOKEN grants broad workspace authority** even though James sends only read requests. James holds it in memory while connected and clears its field on Disconnect. It is never written to `session.json` or logs by James. Memory is not encrypted and a compromised local process or a malicious listener on the selected port could capture the token. Users should run the hub locally, keep it access-controlled, and rotate any exposed token. Remote and Korso-hosted hubs are unsupported. See [Shepherd setup](docs/SHEPHERD.md).

## Screen, voice and model input

Screen capture happens only on an explicit button press, after James hides for three seconds. The picture stays in memory, and it goes to the model only when the person attaches it or presses Guide me or Suggest one action. Guide me and Suggest one action send only the screenshot and the question: no conversation history and no Lab snapshot. On macOS and Linux, tools that need a file (screen capture, whisper.cpp) use a fresh owner-only temporary folder created with create-not-reuse semantics and removed immediately.

Voice can supply chat text or a live goal. It cannot approve input. Model replies, screen text and Lab snapshots are untrusted data. Prompt instructions are not a security boundary: model output can at most propose one allowlisted action for review, and its stated reason is shown on one line, without line breaks or invisible formatting, as the model's words, not as a guarantee. A Lab snapshot goes only with chat questions, so Lab text never reaches the request that proposes an action.

Links in replies open only after James names the site, shows the full address and the person chooses **Open in browser**; only `http` and `https` addresses can open. A model can write any address, and an address can carry text from the conversation or the screen to that site, so James warns when one carries a lot of text after the site name. On Windows and macOS, optional Google Cloud Text-to-Speech is another outbound path: when enabled, James sends the spoken answer text to Google's service. Platform speech remains local when cloud speech is off. The Google API key is stored in the local session settings without encryption; use a restricted key and understand your provider's handling of text and credentials.

## Computer input (Windows only)

The host accepts one click, one allowlisted key or up to 1,000 characters of visible text on one line. Typed text may not contain control characters, the line and paragraph separators U+2028 and U+2029, or invisible formatting characters (zero-width characters, text-direction marks, embeddings, overrides and isolates, tag characters and fillers), which could hide or reorder what the review shows; James checks this before review and the Windows input helper checks it again. No command execution, shell, process launch, action sequence or agent loop is exposed to a model. A model's proposal is parsed strictly: several actions, text around the JSON, duplicate fields, unknown fields, look-alike letters, key chords, non-integer or out-of-range coordinates, and claims of approval are all refused before review (see the adversarial tests in `crates/james-desktop/src/review.rs`). So is a proposal to type a destructive shell command (`rm -rf`, `sudo`, `del /s`, `format C:`, `diskpart`, `Remove-Item`, `curl … | sh`, `powershell -enc` and similar, found at command positions by `crates/james-gate/src/shell.rs`); this is a heuristic list, not a sandbox, and the person can still type such text themselves.

**Instant actions** (`crates/james-gate/src/instant.rs`) turn a short request such as "press enter" into the same kind of proposal without a model. They create no new input path: the result is an ordinary `Action`, reviewed and gated exactly like one chosen on Computer control, and it needs the second-look tick only when James's own checks find a danger, because the person, not a model, chose it. **Review cautions** (`crates/james-gate/src/risk.rs`) are computed by the host from the exact action and the target window's program name and title. Titles come from other apps and are untrusted: they can add a caution but never remove one or enable anything.

The review shows the exact action, including every character of any typing, the window it is meant for and the screenshot, and requires a capture less than 60 seconds old. When a model proposed a click, typing, or Enter, Space, Delete or Backspace (inputs that can press, send, submit or delete), **I checked what this does and where it goes** must be ticked before Allow once is enabled. The same tick is required for any action, whoever chose it, when James's own checks raise a danger caution (Enter in a terminal or a mail or chat app, a click on a checkout page, typed shell commands or card numbers). Window titles in those cautions are reduced to one line of visible characters and at most 60 of them, so an app cannot write sentences into James's caution box. **Allow once** creates the only `ReviewedAction`, a non-cloneable value consumed by one dispatch. A five-second countdown lets the person switch windows; **Cancel**, or Esc while James has focus, stops it. There is no global stop key. The approval expires if the countdown ends more than two seconds late or the wall clock moves backwards.

Before input, James writes `action-intent.json` with create-new semantics and flushes it (on Unix, also its folder, with mode 0600). An existing or unreadable record blocks new input. The record stays until the person confirms they checked the target, including after a restart, crash or uncertain failure, and no interrupted action is ever retried. This is a single-outstanding-action gate with human reconciliation, not a transactional journal, and James cannot verify that an input had its intended effect. Real power loss during a real Windows input has not been tested.

**Target window.** On Windows, capture records which window was in front (handle, process id, process name, title). Immediately before sending, the input helper refuses, and says nothing was sent, if James itself is in front, if a different window or process is in front, if the screen size changed, or if a click would land on a different top-level window. Limits:

- If capture could not tell which window was in front, only the James-in-front check applies; the review warns about this.
- A window that comes to the front in the milliseconds between the check and the input is not prevented.
- The same window may show different content than the screenshot; unchanged identity does not prove unchanged content.
- This is not process isolation: applications running with higher privileges, focus-stealing applications or input from other sources can still interfere. Clicks address the primary monitor only.

Input can submit, send or delete depending on the target, and sent input cannot be undone. Never approve based on a model's reason alone.

Windows helpers run fixed embedded PowerShell scripts through the system PowerShell path; user and model strings travel as JSON on standard input and are never interpolated into commands. Native input uses platform API interop inside those fixed scripts; the Rust workspace forbids `unsafe` code. The helpers are not sandboxed. CI parses every helper and compiles its embedded C# (`scripts/check-powershell.ps1`). On macOS and Linux, helpers are system tools resolved only from fixed system directories (never the search path) and run without a shell; a whisper.cpp program or model path entered in Settings must be an absolute path to an existing file and is trusted as the person's choice. James sends no clicks or keystrokes on macOS or Linux.

## Stored data

Everything James keeps is in one folder: `%LOCALAPPDATA%\Vers3Dynamics\James` on Windows, `~/.james` on macOS and Linux. It holds `session.json` (settings, setup progress, optional cloud-speech API key and, unless turned off, the conversation), `action-intent.json` (the last approved action, including any text to type, until checked), `crash.log`, the Team's `team/` folder (its journal, notes and proposed file contents) and, only after James found its session file unreadable, the untouched original as `session.unreadable-<n>.json`.

- On macOS and Linux the folder is 0700 and every file 0600, written atomically; folders and files left by older versions are tightened on launch. On Windows, James relies on the default per-user permissions of `%LOCALAPPDATA%` and does not change or check them.
- In the unreleased desktop, an empty `profile.lock` coordinates copies of James using the same profile. It remains after **Delete all James data**. The operating system releases the lock on process exit. Do not remove the file while James is running. This mechanism does not protect against older versions, other programs or a hostile local user.
- If James cannot keep a copy of an unreadable session, it pauses session writes even if the warning is dismissed. Restore access and restart before relying on saved changes. Disabling history affects the active session file. Previous recovery copies and the separate Team journal can still contain content.
- Nothing is encrypted at rest. Full-disk encryption (BitLocker, FileVault, LUKS) protects the folder if the computer is lost; another program running as the same user can read it.
- **Keep my conversations on this computer** can be turned off, which removes the saved copy. **Clear conversation…** and **Delete all James data…** remove files after confirmation, but deletion is not secure erasure: backups and disk recovery may find old copies. Delete all also removes the `team/` folder and any kept unreadable session files, and keeps an unresolved action record until the person checks it.
- Screenshots and raw audio are never saved by James. What is sent to a model, including dictated text, screen descriptions and attachments, may be logged by the model app under its own retention policy.

## Development-branch request evidence

The latest chat request retains prepared text messages and selected document
snapshots in memory for inspection. It is not serialized into saved sessions.
The next prepared chat replaces it; guidance/action-proposal requests,
conversation changes, deleting all data, Forget, and exit clear it. Explicit
**Copy evidence JSON** includes document contents, prompts and the answer in the
clipboard; clipboard managers may retain them. Model answers can quote sources
and are saved under the ordinary history setting. Forgetting the record does
not erase those answers or the clipboard. No secure-memory-erasure claim is made.

Source references are checked only for an existing source and line range.
Neither source text nor a valid reference grants authority or verifies a claim.
Sources are treated as untrusted data, never displayed as active Markdown in the
inspector, and are excluded from guidance/action proposals. The context-window
preflight uses an approximate byte budget, not tokenizer or image accounting.
See [Request evidence](docs/REQUEST_EVIDENCE.md).

## Crash reports

A panic on any thread writes `crash.log` beside the session file: the James version, operating system, thread name, the panic message and location, and a backtrace. Panic messages come from James's code, not from conversation text, though a dependency's message could include a value it was handling. The report is never sent anywhere. James shows it on the next launch with an option to delete it; the person decides whether to paste it into a public issue.

## Releases

Release packages are unsigned unless a maintainer configures certificates (see [INSTALLER.md](docs/INSTALLER.md#signing)); Windows SmartScreen and macOS Gatekeeper warn on first launch. Each release carries SHA-256 checksums, GitHub build-provenance attestations and a `release-metadata.json` that states whether anything was signed. These show a file is the one the workflow built; they do not make it trusted by the operating system. James has not had an independent security review.

## Reporting

No production version is supported. Use [GitHub private vulnerability reporting](https://github.com/topherchris420/james/security/advisories/new) for a private reproduction. Do not post credentials, screenshots, or private research in public issues.


## The Team and the Lab evidence interface (preview.6)

The Team's limits (closed action list, capabilities, workspace confinement,
bounded delegation, digest-bound approvals, scoped memory) are enforced by
James's code, not by an OS sandbox; a model reply is never executed, but a
file you approve can still do harm when another program opens it. The team
journal and its blobs are plain files under your account and are not
encrypted. Lab interop tokens are held in memory only and sent only to a
loopback port; a token is a shared secret, not identity, and a digest does
not prove a record true. See [docs/TEAM.md](docs/TEAM.md) and
[docs/LAB.md](docs/LAB.md#optional-evidence-interface-agent-interopv1).
