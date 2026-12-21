# Changelog

James follows [semantic versioning](https://semver.org/). Before 1.0, a minor
version (0.4, 0.5…) may change behaviour or saved-data formats; each entry
says when it does and how older data is handled.

Releases are published only from an explicit `v<version>` tag, by the
workflow described in [docs/INSTALLER.md](docs/INSTALLER.md). Versions before
0.4.0 were never published as releases. A version with a suffix, such as
`0.4.0-preview.1`, is published as a prerelease.

## Unreleased

- **Free Windows signing, ready to switch on.** Releases can be signed through
  the SignPath Foundation, which signs open-source projects for free, in a
  release-only job that needs the maintainer's approval for every request
  ([docs/INSTALLER.md](docs/INSTALLER.md#windows-with-the-signpath-foundation),
  [code signing policy](docs/CODE_SIGNING_POLICY.md)). It is off until the
  project is accepted and configured; releases remain unsigned until then,
  and the Mac app remains unnotarized. Release notes now state the signing
  status recorded in `release-metadata.json`.
- `james.exe` and the Windows installer now carry version information
  (product James and the package version), checked in CI.

## 0.4.0-preview.8 — 2026-12-18

This developer preview includes the James side of Freefall Live Guide. Freefall
and a compatible local vision model are separate installs. The film shows
a development run on a Linux virtual display, not packaged pairing on all platforms.

- **[Compare text locally](docs/GETTING_STARTED.md#compare-two-documents)**
  shows changed lines from two documents, even without a model connected.
  In a blank conversation, drop both files and step through the changes.
  You can also compare them in Review and below the model's answer.
- Linux packages now set explicit directory and metadata permissions so
  builds work with a restrictive file creation mask such as `077`.
- **[Review before sending](docs/REQUEST_EVIDENCE.md#review-before-sending)** shows
  the model, destination, sources, images and prepared messages. Leave earlier
  messages out of this draft and its retries. James checks for changes again
  before sending. **Send** and its keyboard shortcut still send directly.
- Drop up to eight files together. Select a file name to check the captured
  text or image and remove individual files. An invalid batch adds nothing.
  The first conversation offers editable prompts based on your selection.
- Open **Find** with Ctrl+F or ⌘F. Jump between messages with Enter and
  Shift+Enter. Searching saved chats also shows the matching passage.
- If an answer repeats a source line without citing it, **Exact text matches**
  lets you inspect the line and attach it to a follow-up. The missing-reference
  warning stays visible.
- Setup now offers separate guides for LM Studio, Ollama, llama.cpp and other
  compatible servers. Custom ports keep the selected server type. These
  changes require no new dependencies or migration of saved conversations.

- [Freefall live guide](docs/FREEFALL.md#live-guide) follows a selected area
  in a compact window. Change your goal while a reply is arriving, dictate
  a correction or drag over a small control for a closer look. Stop with
  **Stop guide** or **Esc** in James. Windows users can switch to a fresh
  primary-screen capture for one reviewed action.

- Bring a [Freefall task](docs/FREEFALL.md) into chat from **Screen context**.
  Read task notes without a screenshot, or confirm a frame request and
  inspect the picture. Select what to attach before sending. Freefall may
  keep capturing until stopped separately. James adds no new input actions
  or saved settings.

- Already running a model? Choose **Find a running model** on the welcome
  screen. Use a custom port and choose among servers without leaving setup.
  You can stop a search and test the connection again in Settings. Searches
  preserve the current choice. James remembers a remote model warning across
  restarts in a new optional `reported_remote` session field.
- Choose whether to save chats before the first conversation. Everyday and
  research prompts fill in an editable draft. The connection test uses a
  separate greeting and leaves the last chat's request evidence in place.
- A second copy of James waits for you to close the first and retry. If
  James cannot preserve a damaged session, it pauses saves to protect the
  original. An empty `profile.lock` stays in the profile folder.
- A bounded reply queue limits work per frame so long bursts of text leave
  room for keyboard input and Stop.

- First-run setup explains what its test sends and when the model is
  reported to run elsewhere. Returning to the connection step or retrying
  clears the earlier test result. Finishing after a skipped or failed test
  no longer reports a verified connection.

- Try the film’s plate experiment before connecting a model. After setup,
  load the sample notes and edit the question before sending it.
- Read original lines under a document answer even when it has no citations.
  Attach a cited or hand-picked excerpt to a follow-up without reopening the file.
- Stop and failed chat requests restore attached files and workspace snapshots.
  Failed retries and voice turns preserve the typed draft’s file selection.
  The saved session format is unchanged.

## 0.4.0-preview.7 — 2026-12-15

This developer preview adds instant actions and James's own risk cautions to
reviewed computer input, refuses a model's destructive shell typing, and
keeps an unreadable saved session instead of overwriting it. Instant actions
and cautions are checked by automated tests, including GUI tests on the
Windows CI runner; no person has used them on a physical machine yet, and no
real input was sent in testing. Saved data: readable sessions open
unchanged; see the first session entry below for the only new files.

- **Instant actions: ask plainly, no model needed (Windows).** Typed or
  dictated into the message box, "press
  enter", "hit tab", "escape", "next field", `type "see you at 5"` and
  "click at 640, 400" are read by James itself. An **Instant:** line under the
  message box shows what it understood, and **Suggest one action** puts the
  action straight on the review card: no model call, no network, no vision
  model. It is reviewed and gated exactly like an action picked by hand.
  Requests James can't send (Ctrl+S, right or double clicks, F5) get a plain
  reason at once; anything else still goes to the model.
- **The review card names the risk.** James adds its own cautions, worked out
  from the exact action and the window's program and title: typing or Enter
  in a terminal, Enter or a click in a mail or chat app (desktop or web), a
  click on a checkout or payment page, typing on a sign-in page, a payment
  card number, Delete in File Explorer. A danger caution also requires
  **I checked what this does and where it goes**, even for an action you
  chose yourself. Window titles can add cautions, never remove one.
- **A model can no longer propose typing a destructive shell command.**
  `rm -rf`, `sudo`, `del /s`, `format C:`, `diskpart`, `Remove-Item`,
  `curl … | sh`, `powershell -enc` and similar are refused before review,
  even inside `cmd /c "…"`. You can still type such text yourself, with a
  warning.
- New crate `james-gate` holds both (ADR 011). Instant actions and the risk
  rules adapt ideas from Freefall; see PROVENANCE.md.
- **An unreadable saved session is kept, not overwritten.** When
  `session.json` cannot be read (damaged, too large, or saved by a version of
  James with a value this one does not know, as after going back to an older
  release), James used to start fresh and replace it at the next save, losing
  every conversation and setting. It now moves the file aside unchanged as
  `session.unreadable-<n>.json`, restores each top-level part that still reads
  on its own (the model connection, conversations, preferences as a group and
  so on), saves that, and says so above every page until dismissed. New saved
  data: those copies, written only after such a failure and removed by
  **Delete all James data…**; readable sessions open unchanged.
- **Delete all James data… also deletes the Team.** It now stops the team,
  cutting a model call in flight, and removes `<data folder>/team/` (journal,
  notes and proposed file contents), which it used to leave behind.
- **The Team's journal survives a failed write.** A record that fails part-way,
  for example on a full disk, is cut back before the error is reported, so the
  next record no longer lands after the fragment and leaves a journal that
  refuses to open. If it cannot be cut back, no more records are accepted until
  the team is reopened, which sets the fragment aside.
- The README and architecture notes no longer call the Team and the Lab
  evidence interface unreleased; both shipped in preview.6.
- Documentation only: materials for independent first-time testers, a
  paired Windows dictation benchmark script, a recorded Windows ARM64
  rehearsal, and separate beta and production evidence gates.

## 0.4.0-preview.6 — 2026-11-23

This developer preview packages the previously unreleased sculpted floating octopus, bounded four-assistant Team workspace, and optional Lab evidence interoperability from `main`. Team assistants require a model chosen by the user; reviewed writes still require exact-content approval. Lab interoperability requires an explicitly enabled compatible Lab and a user-provided token. Automated checks do not substitute for live-model, real-device, or independent security validation.

- Open the sculpted floating octopus from the toolbar. It waves back, watches the timer beside an hourglass and raises a bell at the deadline. Reduced motion uses a held greeting pose. Due reminders appear above the portrait.

- **Team (Ctrl+7).** Four persistent assistants work on tasks you give them
  through `james-agents`: bounded delegation, workspace-confined reads,
  host-checked citations, scoped memory with provenance and Forget, routines,
  and file writes only after you approve the exact content. Every step is a
  hash-chained journal entry in `<data folder>/team/`, verified on open;
  interrupted work waits for you after a restart. New saved data: the
  `team/` folder; nothing else changes and older sessions open unchanged.
  [docs/TEAM.md](docs/TEAM.md).
- **Lab evidence interface.** The Lab page can read sealed evidence from a
  Lab whose operator enabled `agent-interop/v1`, recompute its digest, and
  send one reviewed proposal to the Lab's review queue. Tokens are never
  saved. [docs/LAB.md](docs/LAB.md#optional-evidence-interface-agent-interopv1).
- New crates `james-agents` and `james-interop`; `serde_json`'s
  `float_roundtrip` feature is enabled so Lab digests recompute exactly.

## 0.4.0-preview.5 — 2026-11-15

This developer preview makes live Talk conversations, optional Google Cloud
speech, multiple attachments, guided step checks and guarded Windows typing
Undo available in packaged downloads. The companion now features a small
illustrated octopus. Features remain opt-in and subject to the documented
platform and safety limitations.

- **Clearer conversation history.** Saved chats are grouped by elapsed age and
  show when they were saved. A separate current-conversation card returns to
  the composer without discarding its draft, screenshot, attachments or review.
  Missing and future timestamps are labelled as unknown.
- **Choose which guidance numbers to show.** Toggle each numbered Guide me mark
  from the chat preview or Screen context, or restore all numbers. An open
  desktop overlay updates immediately; hiding the last number closes an overlay
  with no user drawings. Visibility does not perform or complete a step.
- **Follow a checklist at your own pace.** Numbered Guide me instructions now
  show completed, current and upcoming steps, with Pause, Resume, Complete and
  End controls. Progress works with screenshot numbers switched off and records
  only your confirmation. A later answer or new capture retires the old guide.
- **Reject malformed guidance coordinates.** Signed, decimal and otherwise
  malformed model tuples no longer get reinterpreted as positive pixel locations.
- **Attach several files to one question.** Select up to eight PDFs, UTF-8
  text files, PNGs, JPEGs or WebP images together (96 KiB of text and 16 MiB
  of images in total), review each one, and remove any single file before
  sending. Files are sent only with the next chat question and are restored if
  that request fails or is interrupted, so a refused reply never silently drops
  them. A screenshot question and attached images remain mutually exclusive.
- **Live voice conversations.** Talk now keeps listening through silences for
  follow-ups until ten minutes pass without a spoken turn, instead of pausing
  after each 15-second silence.
  Pressing the Talk chord while James is speaking interrupts it so you can talk
  over the answer, and the conversation continues listening.
- **Optional Google Cloud speech.** Answers can be read aloud through Google
  Cloud Text-to-Speech on Windows and macOS: a voice language code and
  optional voice name are set in Settings, and the API key stays in this
  computer's session file. While it is on, the spoken text is sent to
  Google — the one voice path that leaves the computer, so it is opt-in.
- **Advisory step checks.** A guided checklist offers "Check it worked"
  after a step is ticked off: it takes a fresh screenshot and asks the model
  whether the step looks done. It never ticks a step, clicks or types.
- **Guarded undo for reviewed typing.** After approved typing, Computer
  control offers to remove exactly those characters with one checked action:
  the same window is rechecked immediately before the backspaces are sent.
  The offer is one-shot and expires after ten minutes; model replies cannot
  propose it.
- **The companion octopus.** A small eight-armed octopus is painted
  directly in the companion window, without an emoji font dependency.
  Its color and accessible label reflect resting, watching a timer, and
  ringing its bell. It never claims to take an action.
- **CI reliability.** Fixed two Unix speech compilation mismatches and made
  two text-input GUI tests use bounded repaint frames, preserving their
  behavior assertions.

## 0.4.0-preview.4 — 2026-11-11

This preview brings document citations, request evidence, searchable history,
and the optional read-only Shepherd panel to the downloadable apps. Manage
context beside Send, review attached text, and keep long drafts in view in
Companion mode. Windows builds also include reviewed file and desktop utilities.

### Added

- **Optional Shepherd wallboard.** The new Shepherd tab reads a locally self-hosted hub's authenticated workspace landscape, showing agent presence, work claims and announcements without running agents or granting them computer-input authority. Connection is opt-in; token and snapshots are memory-only. The tab uses James's existing loopback-only transport and cannot reach a hosted/remote hub. See [setup and limitations](docs/SHEPHERD.md). Automated fixtures cover the connection and parsing. A live hub has yet to be exercised.
- **Inspectable document answers.** Text/PDF attachments and selected workspace
  files receive request-local source IDs and line numbers. Expand model citations
  to read the supplied lines; missing, malformed and out-of-range references are
  disclosed. Location checks do not verify that a claim is true or supported.
- **Request evidence.** Inspect the latest chat's prepared messages, model,
  source snapshots, image-selection description, omitted history and outcome.
  Explicitly copy a JSON record or forget it. Records stay in memory and are
  never saved in conversation history. See [Request evidence](docs/REQUEST_EVIDENCE.md).
- **Local conversation search.** Filter retained history by literal words in
  titles and messages without contacting a model.

### Fixed

- Refuse fixed document/question context that exceeds the model's advertised
  window under the existing byte-budget heuristic, before consuming the draft
  or attachments. Previously only conversation history was trimmed. This is
  an estimate, not exact token accounting, and excludes image token costs.

### Other additions

- **Conversation and Companion UX.** Preview and remove attachments beside
  Send, use a screenshot in chat, open History with search focused, and scroll
  a long draft inside the composer. Narrow windows group secondary controls
  into menus.
- **Revise a copy.** Preview one small source file, send its frozen contents
  with revision instructions, review the complete output and create a new file.
  Existing source and destination files are never overwritten.
- **Reviewed Windows settings pages.** Choose a common settings page manually
  or ask the model to select one, then review its fixed destination before opening.
  James does not change the setting.
- **Configurable global shortcuts.** Edit summon, Talk and Dictate chords in
  Settings. Enabled chords must be distinct; a failed replacement keeps the
  previously registered chord.
- **Reviewed workspace context.** List a selected directory, preview up to three
  explicitly chosen text files, and attach their frozen contents to the next
  chat question. Each file is limited to 4 KiB; hidden files and links are not
  included. File contents are not saved in conversation history.
- **Windows media controls.** The floating companion can explicitly refresh
  now-playing information and request play/pause or next. Native media sessions
  have not yet been verified against real players.
- **Reviewed creation of a new text file.** Specify a directory, filename and
  instruction, then review the model's proposed contents before creation.
  Existing files are never overwritten; edits to existing files are not yet
  supported.
- **Reviewed dictation into another Windows app.** Opt in through the Dictate
  shortcut, focus the destination field, and review the transcript and target.
  After confirmation, return to the field during the three-second countdown.
  James checks the native window and control before sending Unicode input; the
  clipboard is unchanged. Custom controls can change internal focus, and native
  delivery still needs real-app verification.
- **Companion docking on Windows.** The floating companion can snap to the
  left or right edge of the primary display when its geometry is verified.
- **Desktop guidance on Windows.** Show screenshot marks and numbered Guide me
  steps over the primary display in a click-through window. It checks geometry,
  expires with the screenshot, and is hidden during capture. Model-placed marks
  may be wrong; native behavior still needs real-device verification.
- **Optional voice shortcuts.** Ctrl+Shift+V starts Talk and Ctrl+Shift+D starts
  Dictate (Command instead of Ctrl on macOS). Dictation ends on a
  pause; these are not hold-to-record shortcuts. Wayland remains unsupported.
- **Local reminders.** Due reminders open the floating companion while James
  runs. Optionally save them on this computer to resume after restart.
  They are not delivered as OS notifications.
- **Floating companion.** Settings can open a movable always-on-top companion
  with a simple timer. It is hidden during screen capture; the timer runs only
  while James is open and reports completion in the companion window.
- **File attachments.** Drop a file on James or use **Attach file** to enter a
  path. Chat supports UTF-8 text, extractable PDF text, PNG, JPEG and WebP.
  Files are limited to 16 MiB and extracted text to 24 KiB. Image-only PDFs
  need OCR outside James. Attachments are not saved in conversation history.
- **Conversation history.** New conversation archives the current chat; History
  resumes or deletes earlier chats. Up to 20 archives share the existing
  80-message/512 KiB retention budget. Turning off history removes current and
  archived conversation text from saved settings.
- **Compact companion and optional global summon.** Companion opens a smaller,
  always-on-top view. Enable Ctrl+Shift+Space (Command+Shift+Space on macOS) in
  Settings to summon it. Registration errors are shown; Wayland is unsupported.
- **Point and draw on screen context.** Add colored marks, undo or clear them,
  and inspect the selected region before sending. A failed crop stops the
  request. Talk preserves the typed draft and its screenshot attachment.
- **Second-pass review of a proposed action.** Before you review a click, key
  press or typing that **Suggest one action** proposed, a second model pass
  looks at the same screenshot and writes a short note — flagging anything
  irreversible or off-target — shown with the action on the review card. You
  still approve every action yourself; the note is a prompt to look, not a
  gate. On by default; it costs one extra model request, so it adds a short
  wait, and can be turned off in **Settings → Reviewed actions**. The
  advisory review never authorizes an action; each action still needs
  separate human approval.
- **Choose which monitor to capture.** When more than one display is
  connected, the Screen context page shows a **Monitor** picker next to the
  capture button, so you can grab a screen other than the primary one. Vision
  questions and **Guide me** work on any monitor. Reviewed clicks stay
  primary-only — the input helper positions the cursor in primary-screen
  pixels — so **Suggest one action** and click-to-point are offered only for a
  primary-screen capture and explain why on another monitor. With a single
  display the picker stays hidden and nothing changes.
- **Ask about just part of the screen.** On the captured screenshot, drag a
  box over the area you mean; your next attached chat question then sends only
  that area to the model, not the whole screen. A size readout and a **Use
  whole screen** button show and clear the selection, which is outlined on the
  picture. Guide me and Suggest one action are unchanged — they still send the
  whole screenshot, because they rely on whole-screen coordinates. The crop is
  made in memory for the request only and never saved.
- **Choose the voice that reads answers aloud.** **Settings → Voice** now lists
  the text-to-speech voices installed on your computer (the Windows voices, or
  the macOS and `espeak-ng`/`speech-dispatcher` voices on the other systems) and
  reads new answers and **Talk** replies in the one you pick. The list loads off
  the interface thread so it never blocks; leaving it on **System default**, or
  choosing a voice the computer later removes, keeps the built-in voice. The
  choice is saved with your other settings. James still speaks only on your
  computer, with no cloud voice.
- **Copy conversation** and **New conversation** above the chat, reachable
  even after scrolling through a long answer. Copy produces a Markdown
  transcript without screenshots or the unsent draft. New conversation
  (Ctrl+N, or ⌘N on Mac) asks before clearing messages, draft, screenshot,
  attachments and any unapproved action proposal. Settings and unresolved
  approved-action records stay.

### Security

- **The review shows every character James will type**, in a scrollable
  box, instead of the first 200. The record of an unchecked action shows it
  the same way. Only the countdown, which points back to that review,
  shortens it.
- **Typed text can't hide or reorder what the review shows.** James and the
  Windows input helper both refuse the line and paragraph separators
  (U+2028, U+2029) and invisible formatting characters: zero-width
  characters, text-direction marks, embeddings, overrides and isolates, tag
  characters and fillers. Emoji, accents and every script still type. Window
  titles have the same characters replaced before they're shown.
- **A second, deliberate step for risky model proposals.** When a model
  proposes a click, typing, or Enter, Space, Delete or Backspace, Allow once
  stays off until **I checked what this does and where it goes** is ticked.
  Actions you set up yourself are unchanged.
- **A model's reason is one plain line in its own frame**, with line breaks
  and invisible characters removed, so it can't pass itself off as James's
  text on the review card.
- **The Lab snapshot goes only with chat questions.** Guide me and Suggest
  one action send the screenshot and the question alone, so text from
  whatever answers on the Lab port can't shape a proposed action.
- **Links in replies ask before opening.** A dialog names the site the link
  really goes to (a user name before `@` doesn't count), shows the full
  address, and warns when it carries a lot of text after the site name,
  which a model-written link could use to send conversation or screen text
  away. The link opens only from **Open in browser**; Esc or Cancel closes
  the dialog without stopping anything else.

### Fixed

- **Save failures stay visible** above every page, with **Retry saving**.
  A later status cannot hide them, and clearing a conversation or turning
  history off no longer reports success when writing the file fails.
- **Ask again** keeps an unsent draft and its screenshot attachment. The
  screenshot selected for that draft is never sent with the retry.
- **Long messages no longer disappear when saved.** A message over 32 KiB
  is shortened at a character boundary with a visible note, including when
  an interruption label puts a partial answer over the limit.
- **History stays reloadable.** The newest 80 messages are limited to
  512 KiB of text so escaped JSON stays below the 4 MiB read limit.
  Oversized settings leave the previous file intact. The file writer also
  enforces history-off itself, so callers cannot accidentally save messages
  when retention is disabled. Existing session files remain compatible.

## 0.4.0-preview.3 — 2026-10-12

Guide me's step numbers become a setting, off by default, after a real
model placed them well away from the buttons it meant.

### Changed

- **Guide me's step numbers are off by default.** Turn them on in Settings →
  Guide me. Your model decides where each number goes. In a test with
  Gemma 4 E4B in LM Studio, on synthetic screens with known button
  positions, the written steps were right but the numbers landed 150 to 270
  pixels from the buttons they meant. When numbers are shown, James now says
  the model placed them and they may be off. With them off, Guide me sends
  exactly the request it did before step numbers existed.

## 0.4.0-preview.2 — 2026-10-12

A second developer preview: Guide me marks its steps, and screen and voice
features work with models whose chat template accepts one system message.

### Added

- **Guide me marks its steps.** Each suggested step is numbered on your
  screenshot, under the answer and on the Screen page, where the model says
  its button, field or link is. The marks are drawn on James's copy of the
  picture, never over your screen, and they only point: you still take each
  step yourself. The model gives them on one extra line of its answer, which
  James removes before the answer is shown, saved or read aloud; marks off
  the picture, beyond step three or repeated are ignored. A model that leaves
  the line out still gives the same written steps.

### Fixed

- **Guide me, Plan and voice conversations failed with some models**, such as
  Qwen 3.5 in LM Studio, whose chat template accepts only one system message
  ("System message must be at the beginning"). James now sends all its
  instructions as one system message.

## 0.4.0-preview.1 — 2026-10-12

The first published build of 0.4.0, released as a prerelease because it is a
developer preview.

The first version prepared for people who are not developers. See
[docs/END_USER_READINESS.md](docs/END_USER_READINESS.md) for what has and has
not been verified; the release classification is **developer preview**.

### Added

- **Guided first-run setup** in five steps: what James is, how to get LM
  Studio or Ollama on your operating system, Find my model server, a real
  test message, and what screen capture, permissions and reviewed input mean.
  Progress is saved after every step and resumes after a restart.
- **What a model can do**, asked of its own server: whether it reads images,
  whether it can chat, its context window and whether it is loaded (Ollama,
  LM Studio, llama.cpp). Screen features are switched off when the server
  says a model cannot read images.
- **Cloud models are flagged.** Ollama models that run on another computer
  are labelled, warned about, and never chosen automatically.
- **Conversation:** Markdown rendering with copyable code blocks, Copy, Ask
  again, Try again, a prominent Stop, a "thinking" indicator for reasoning
  models, example questions, and the model and app in the title bar.
- **Appearance and accessibility:** light, dark and system themes, high
  contrast, text size from 80% to 200%, reduced motion, keyboard shortcuts
  (F1 lists them) and screen-reader support through AccessKit.
- **Privacy controls:** keep conversations off disk, clear a conversation, or
  delete all James data (an unchecked action record is kept until checked).
  On macOS and Linux, James's folder and files are readable only by you.
- **Action recovery** shows exactly what an interrupted action was, where,
  when, and what is known about whether it happened, on every platform.
- **Windows target check:** a screenshot records the window in front; input
  is refused unless that same window is in front (and, for a click, under
  the point), and never sent to James itself.
- **R.A.I.N. Lab:** Find the Lab, plain-language results that say whether
  each is supported in the simulator and whether it was replayed, model
  hypotheses labelled as such, the Lab build, gentle retries while offline,
  and a preview of exactly what would be shared with the model.
- `cargo run -p james-models --example probe`: check any local model server
  from a terminal on any operating system.
- Linux packages include AppStream metadata for software centres; the
  Windows uninstaller asks whether to delete your conversations (default:
  keep them).
- Release builds can be Authenticode-signed (Windows) and signed and
  notarized with a Developer ID (macOS) when a maintainer configures real
  credentials; releases carry build-provenance attestations and a
  `release-metadata.json` that states whether signing happened. Windows
  signing works with Azure Artifact Signing, Microsoft's service that keeps
  the key in its own hardware (new certificates can no longer be issued as a
  `.pfx` file), or with an existing certificate file; setup is in
  [docs/INSTALLER.md](docs/INSTALLER.md#getting-a-windows-signing-identity).
- Every package includes `THIRD-PARTY-NOTICES.txt`: the license of each
  open-source crate built into that package and the texts the crate
  publishes, generated from `Cargo.lock` by `tools/notices`.
- **What's new after an upgrade.** From this version on, the first time an
  upgraded James starts it shows that version's notes from this changelog,
  built into the app. Got it, Esc or the close button dismisses them for
  good. James still never connects to the internet to look for updates.

### Changed

- Clear errors with a next step for: a server not running, a missing or
  unloaded model, a full context window, a model that cannot read images or
  chat, a model still loading, and a model that needs a sign-in. The
  server's own words are always shown too.
- **Screenshots wait for James to leave the picture** (Windows). After the
  three-second delay, the capture helper checks that none of James's windows
  still covers the screen, waits for the display to finish redrawing, and only
  then takes the picture. If James is still visible after 1.5 seconds, the
  picture is taken anyway and James says it may appear in it.
- Screenshots are scaled to at most 1600 pixels before a model sees them;
  suggested clicks are mapped back to full-screen coordinates for review.
- Conversation history is trimmed to fit a known context window, and James
  says when older messages were left out.
- A reply may take at most 30 minutes in total, in addition to the existing
  two-minute silence limit.
- The action record format is now `james-action-intent/v2` (id, time,
  screen, target window and outcome). A v1 record from 0.3 is still read and
  still blocks new actions until checked.
- The session file gains `keep_history`, `preferences`, `setup` and
  `last_version`. Sessions from 0.3 load unchanged; one with a model already
  chosen skips setup.

### Fixed

- The Lab's `report` field, a file path inside the Lab, is no longer shown
  as if it were the report's text.
- Characters the bundled font cannot draw no longer appear in the interface.
- The desktop needs Rust 1.88, not 1.85 as the README said; its crates now
  declare it and CI checks it.

### Security

- Files James writes are created owner-only and written atomically, with
  their folder synced; older, looser files are tightened when loaded.
- Model proposals are tested against duplicate fields, look-alike action
  names, key chords, action lists, self-approval fields and out-of-range
  numbers. None can produce an approval.

## Before 0.4.0 (unreleased development)

- **0.3.0:** screen capture, Windows voice and reviewed Windows input, live
  read-only Lab context and the Windows installer; then Ollama, llama.cpp and
  OpenAI-compatible providers, voice conversations, Guide me and whisper.cpp
  listening on macOS and Linux, the `james-loopback` transport (a port is the
  whole address), streamed replies with a Stop that closes the connection,
  Find my model server, crash reports, and packages for macOS and Linux.
- **0.2.0:** the native Rust desktop with LM Studio integration.
- **0.1.0:** the `james-core` supervision contracts: one-use approvals,
  policies, budgets and journaled dispatch.
