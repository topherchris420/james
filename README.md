<div align="center">

# James

**An open-source desktop AI companion. Built around the model you choose.**

Chat, talk, explore your screen, and work with documents — with context you can inspect and computer input you review.

[![Developer preview](https://img.shields.io/badge/preview-0.4.0--preview.7-997dc7?style=flat-square)](https://github.com/topherchris420/james/releases/tag/v0.4.0-preview.7)
[![MIT license](https://img.shields.io/badge/license-MIT-35343a?style=flat-square)](LICENSE)
[![Core CI](https://img.shields.io/github/actions/workflow/status/topherchris420/james/ci.yml?branch=main&style=flat-square&label=core%20CI)](https://github.com/topherchris420/james/actions/workflows/ci.yml)
[![Desktop CI](https://img.shields.io/github/actions/workflow/status/topherchris420/james/desktop.yml?branch=main&style=flat-square&label=desktop%20CI)](https://github.com/topherchris420/james/actions/workflows/desktop.yml)

**[Download James](https://github.com/topherchris420/james/releases/tag/v0.4.0-preview.7)** · **[Get started](#get-started)** · [Explore the features](#meet-your-desktop-companion) · [Data & control](#your-context-your-call) · [Build from source](#under-the-hood)

Windows · macOS · Linux &nbsp; / &nbsp; Native Rust desktop &nbsp; / &nbsp; No James account required

<a href="https://cdn.jsdelivr.net/gh/topherchris420/james@9e00b7ee1796940b8ce371169449f3b77501d51f/docs/assets/marketing/james-live.mp4"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/marketing/james-live.jpg" /><img src="docs/assets/marketing/james-live.webp" alt="James × Freefall. Watch with sound as James reads a selected button and follows its change from Match levels to Run comparison." width="896" /></picture></a>

**Can you see a sound?** · **[▶ Watch with sound](https://cdn.jsdelivr.net/gh/topherchris420/james@9e00b7ee1796940b8ce371169449f3b77501d51f/docs/assets/marketing/james-live.mp4)** · [Download MP4](https://github.com/topherchris420/james/raw/9e00b7ee1796940b8ce371169449f3b77501d51f/docs/assets/marketing/james-live.mp4) · [Visual transcript](docs/assets/marketing/README.md#can-you-see-a-sound) · 48.5 seconds · 1080p

<sub>The silent preview shows James reading a button as its label changes. The full film opens with illustrated sand patterns and a scripted chat, then shows the <a href="docs/FREEFALL.md#live-guide">Freefall live guide</a> running in the development build.</sub>

**Try the film’s experiment in the [development build](#under-the-hood).** Choose **Try without a model** on the welcome screen. Read the two observations and design a third trial. After setup, **Load sample question** lets you compare your own model’s reasoning with the film. [See the walkthrough](docs/GETTING_STARTED.md#try-the-plate-experiment). This feature is unreleased.

<img src="docs/assets/james-conversation.png" alt="Recorded James desktop conversation on Linux, with Gemma 3 4B served by Ollama. The interface shows conversation, screen context, computer control, Lab and settings navigation." width="1000" />

<sub>Actual application capture from the 12 October 2026 Linux validation session; the interface predates preview.5. The model's answer is a demonstration, not a verified scientific finding. <a href="docs/VALIDATION.md#end-user-release-session-2026-10-12">Read the session record</a>.</sub>

</div>

James connects to a model server running on your computer: **Ollama, LM Studio, or llama.cpp**. Choose a model, bring the context that matters, and keep the conversation close to your work. Developed by [Vers3Dynamics](https://vers3dynamics.com/), with optional read-only connections to R.A.I.N. Lab and a local Shepherd hub.

> [!NOTE]
> **Developer preview · v0.4.0-preview.7.** The current release adds instant actions (simple requests such as "press enter" are understood without a model) and James's own risk cautions on the reviewed-input card to the earlier chat, voice, document, guidance, octopus, Team and Lab features. Instant actions and cautions are checked by automated tests on the Windows CI runner but have not yet been used by a person on a physical machine. Team automation depends on your chosen model and is not independently validated on real workflows. Platform support varies; physical Windows/macOS use, accessibility, and independent security validation remain incomplete. Read the [release notes](CHANGELOG.md#040-preview7--2026-12-15) and [platform evidence](docs/PLATFORM_SUPPORT.md).

**New to local AI?** [Volunteer to test first-time setup](https://github.com/topherchris420/james/issues/45). If you’d like to take part, wait for the coordinator’s download before installing or reading the setup guide.

## Your model. Your question. Your decision.

Explore with a model of your choosing, influence the inquiry by selecting which context to share, and inspect the answer with checkable sources and deliberate follow-up. James is a companion for reasoning, not an automatic authority. [Experience design](docs/EXPERIENCE_DESIGN.md).

<a id="01-the-apparatus"></a>

## Meet your desktop companion

| A little help with… | What James brings |
| --- | --- |
| **Thinking things through** | Stream answers from your chosen model. Stop a reply, ask again, copy the conversation, or search retained chat history locally. In the development build, press Ctrl+F or ⌘F to find a message in the current conversation. |
| **What is on your screen** | Capture on request, inspect the preview, select a region, and ask a vision-capable model. **Guide me** offers numbered instructions and a checklist you control. |
| **The files in front of you** | Attach text, extractable PDFs, and supported images. Review up to eight files before sending; inspect line references in document answers. Scanned PDFs need OCR outside James. |
| **Live screen guidance** *(development build)* | [Start a Freefall live guide](docs/FREEFALL.md#live-guide). Choose an area, type or dictate a goal and get a hint as the app changes. Drag over a detail to help the model read it. Pause or change direction mid-answer. |
| **Picking up a Freefall task** *(development build)* | Read a local Freefall task and its notes, inspect an optional screen image, and choose what to attach to chat. Ask James to cite the notes. [Connect Freefall](docs/FREEFALL.md). |
| **A conversation out loud** | Use Talk, Dictate, and read aloud. Live Talk accepts follow-ups and lets you interrupt spoken replies with the Talk shortcut. Voice setup depends on your platform. |
| **Keeping your place** | Summon a compact conversation view or open the floating octopus companion with a timer and reminders. Timers and reminder delivery require James to stay open. |
| **Taking a deliberate next step** | On Windows, review one proposed click, key, or text entry before allowing it. Type or dictate "press enter" or `type "hello"` and James reads it instantly, with no model. The review card warns in plain words before a send, a payment, a terminal command or a sign-in. Guidance and spoken replies never authorize input. |
| **A team for bigger tasks** *(preview.6)* | Give a task to four persistent assistants — Coordinator, Researcher, Writer, Reviewer — that delegate within bounds, read only the folder you choose, keep notes you can inspect or forget, and write a file only after you approve its exact content. [The Team](docs/TEAM.md). |

**Floating octopus** *(preview.6)*. Select **Octopus** in the toolbar to open the desktop companion. It rests in lavender, watches a brass hourglass while the timer runs, and lifts a handbell when time is up. Click the portrait or focus **Wave hello** and press Space to get a wave back.

<p align="center">
<img src="docs/assets/james-octopus.webp" alt="Three Linux captures of the floating companion. A lavender octopus at rest, a blue octopus watching the countdown, and a coral octopus holding a bell after the timer finishes." width="900" />
</p>

<a id="what-preview7-adds"></a>
<a id="what-preview6-adds"></a>
<a id="what-preview5-adds"></a>
<a id="what-preview4-adds"></a>
<a id="on-main-after-preview4-unreleased"></a>

**New in preview.7:** **instant actions** — type or dictate "press enter", `type "hello"` or "click at 640, 400" and James reads it itself, with no model, then shows it for review; **plain-language cautions** on the review card before a send, a payment, a terminal command or a sign-in, with an extra tick required for anything dangerous; a model can no longer propose typing a destructive shell command; and an unreadable saved session is kept instead of overwritten. Windows only for input. [Changelog](CHANGELOG.md#040-preview7--2026-12-15).

**Also in preview.6:** the interactive sculpted octopus with timer, reminders and a wave; **Team (Ctrl+7)** with four bounded assistants, scoped memory, inspected tasks, and exact-content file approval; and **Lab evidence interoperability** for compatible, explicitly enabled R.A.I.N. Lab instances. These features remain experimental and under your control. [Full changelog](CHANGELOG.md) · [Team guide](docs/TEAM.md) · [Lab guide](docs/LAB.md).

**Also in preview.5:** live Talk follow-ups, optional Google Cloud speech on Windows/macOS, multiple attachments, **Check it worked** for guidance, and guarded typing Undo on Windows. Step checks are advisory; Undo is a one-shot backspace attempt, not a general rollback.

## Ask. Inspect. Decide.

<p align="center">
<img src="docs/assets/marketing/james-inspect.webp" alt="Ask. Inspect. Decide. A closer look at every answer. Concept artwork of three translucent glass document layers on graphite." width="1200" />
</p>

**Try it with two versions of the same document** *(development build)*. Drop both files into a blank conversation and expand **Compare text locally**. James highlights changed lines without calling a model. For a second opinion, choose **Compare sources** and open **Review** to check the model, source lines and prepared messages before sending. [Walk through the controls](docs/GETTING_STARTED.md#compare-two-documents).

[Connect your model](docs/GETTING_STARTED.md#if-you-built-the-latest-source) · [See what Review includes](docs/REQUEST_EVIDENCE.md#review-before-sending) · [Read the Linux test results](docs/VALIDATION.md#first-conversation-2026-12-17)

In the [sample experiment](docs/REQUEST_EVIDENCE.md#when-a-model-copies-a-line), a small local model repeated both observations but missed a crucial detail. The louder note was also higher. Check the lines before accepting the explanation.

- **Bring the source.** Attach a document or preview selected workspace text files. James supplies line-numbered text and asks the model to cite it.
- **Check the reference.** Expand **Check the sources** to read the supplied lines. Missing or invalid references are flagged. A valid location does not prove the claim is supported or true.
- **Inspect the request.** **Request evidence** shows the latest chat's model, prepared text messages, source snapshots, omitted history, and completion state. Explicitly copy the record or forget it. It stays in memory and is not saved with chat history.

Source attachments belong to one question; reattach them for a source-based follow-up. Model answers that quote a source still follow your conversation-history setting. [How request evidence works](docs/REQUEST_EVIDENCE.md).

### Campaign illustration

<img src="docs/assets/marketing/james-hero.webp" alt="James. Intelligence. At your side. Your model. Your context. Your call. A lavender octopus on a soft white background." width="1200" />

*Concept artwork. [Artwork provenance](docs/assets/marketing/README.md).*

<a id="03-first-operation"></a>

## Get started

You need **James + a running model server + a downloaded model**. James does not bundle or install the model.

### 1. Download the preview

Choose a package from [v0.4.0-preview.7](https://github.com/topherchris420/james/releases/tag/v0.4.0-preview.7).

| Your computer | Release asset |
| --- | --- |
| Windows 10/11, x64 | `James-0.4.0-preview.7-windows-x64-setup.exe` or `…-portable.exe` |
| macOS 11+, Apple silicon or Intel | `James-0.4.0-preview.7-macos-universal.zip` |
| Ubuntu 22.04+, Debian 12+, Mint 21+, x64 | `james_0.4.0-preview.7_amd64.deb` |
| Other Linux x64, glibc 2.35+ | `James-0.4.0-preview.7-linux-x86_64.tar.gz` |

Windows and macOS downloads are unsigned. Check `SHA256SUMS.txt` and the available build-provenance attestations on the release. These verify integrity and build origin, not software safety. **Windows ARM has no native package.** An [earlier x64 build was tried under emulation](docs/VALIDATION.md#windows-arm64-desktop-rehearsal-2026-12-01). [Installation details](docs/INSTALLER.md) · [Platform support](docs/PLATFORM_SUPPORT.md).

### 2. Start your model server

For the documented Ollama setup, install [Ollama](https://ollama.com/download), keep it running, and download the model used in the recorded demonstration:

```bash
ollama pull gemma3:4b
```

Already have a model? Use it if your server exposes a supported chat API. Screen questions require a model that can read images.

| Server | Default port | Validation so far |
| --- | --- | --- |
| [Ollama](https://ollama.com/) | `11434` | Recorded real chat, streaming, image requests, and failure handling on Linux |
| [LM Studio](https://lmstudio.ai/) | `1234` | Protocol fixtures and a limited marker experiment; full real-server validation remains open |
| [llama.cpp](https://github.com/ggml-org/llama.cpp/tree/master/tools/server) | `8080` | Recorded real chat, streaming, image requests, and failure handling on Linux |

For a graphical setup, load a model in LM Studio and enable its **Developer** server. Authenticated model servers are not currently supported. Other OpenAI-compatible servers may work; compatibility is not universal.

### 3. Say hello

Open James and follow the five-step setup: **Welcome → Model app → Connect → Test message → Screen permissions**. If discovery fails, choose your server and local port in **Settings**, then select a model.

**Building from source?** Choose **Find a running model** to skip the installation walkthrough, or **Use a different port** in Connect. Decide whether to keep chats before your first question. Recheck a model later under **Settings → Test this connection**. These changes are [unreleased](CHANGELOG.md#unreleased).

Try one question, inspect which model answered, and stop a long response. Then attach a document or preview a screenshot before sharing it. Configure optional voice and history retention in Settings when you are ready.

**[Follow the complete first-run guide](docs/GETTING_STARTED.md)**

<a id="04-human-control-of-computer-input"></a>

## Your context. Your call.

James asks you to choose what the model sees and review computer input before it runs.

| Boundary | What it means in practice |
| --- | --- |
| **Local model connection** | Model, Lab, Freefall and Shepherd connections use loopback addresses on this computer. A separately running server can still relay to the cloud; check its configuration. |
| **Selected context** | Screenshots are captured on request. Text, images, and documents go to the model when you submit them or request guidance. Capturing a preview alone does not send it. |
| **Freefall capture** *(development build)* | Reading tasks requests no image. Previewing a frame can start continued capture in Freefall. Live guide automatically shares the changing selection with your model for up to three minutes. Stop capture separately in Freefall or shut down its MCP server. |
| **Optional cloud speech** | Google Cloud Text-to-Speech sends text selected for playback to Google on Windows/macOS. It is opt-in; platform speech is the default. The API key is stored locally without encryption. |
| **Local history** | Retained conversations and preferences live in local `session.json`. History can be turned off. Local files are not encrypted against another process with the same user access. |
| **One reviewed Windows input** | You review the exact proposed input. **Allow once** starts a countdown; expiry, intent-record, and target checks gate dispatch. You then inspect the result. |
| **No James telemetry** | No analytics, automatic crash upload, or automatic update checks. Model-server logs, cloud speech, and links you choose to open have their own data handling. |

**Control has limits.** James is not an OS sandbox. A target window can change after capture, input can have irreversible effects, and Esc cancels only while James has focus. There is no system-wide emergency key. Interrupted actions are shown for human reconciliation and never automatically retried. A second model's advisory review cannot authorize an action.

Windows typing Undo, when offered, expires after ten minutes and attempts backspaces against a rechecked target. Intervening edits can make restoration incorrect. It does not reverse clicks, submissions, or arbitrary OS effects.

[Security and storage details](SECURITY.md) · [Supervision contract](docs/SUPERVISION.md)

<a id="05-research-connection"></a>

## A team at your side

*New in preview.6.* Open **Team** (Ctrl+7), choose a workspace folder, and give a task to the Coordinator. It can hand parts to the Researcher (reads and quotes files), the Writer (drafts and proposes files) and the Reviewer (has James check every `[path:line]` citation). Each assistant uses the model you chose in Settings; every reply must be one action from a closed list, and James's own code decides whether it is allowed.

| You stay in control | How |
| --- | --- |
| **Nothing is written without you** | A proposed file shows its exact content and SHA-256. **Approve this exact change** applies it only if the file is unchanged since the proposal. |
| **Bounded delegation** | Two levels deep, four sub-tasks per task, no assistant twice on one chain, and a sub-task's budget comes out of its parent's. |
| **Inspectable memory** | Each note shows who can see it, who wrote it and which files it came from. **Forget** deletes its words. |
| **A record you can check** | Every step is one hash-chained journal entry, verified each time James opens it. After a restart, interrupted work waits for you; nothing is retried on its own. |
| **Stop at any time** | Cancel stops a task and everything below it, including a model reply in progress. Pause holds the whole team. |

Try it without a model server: `cargo run -p james-agents --example team_demo -- --approve`. With small local models (Qwen2.5 1.5B and 3B through llama.cpp) the team did **not** complete the demonstration task; the limits held and nothing was written. [Recorded runs and limits](docs/TEAM.md#demonstration-a).

## A window into the lab

Connect James to a locally running [R.A.I.N. Lab](https://github.com/topherchris420/lop-nur-twin) — **Recursive Architecture for Intelligent Nexus** — to inspect research status and evidence labels. The view separates observed activity, simulations, replay status, and hypotheses. Sharing a Lab snapshot with ordinary chat requires opt-in and preview; guidance and action proposals do not receive it.

*New in preview.6:* when the Lab's operator turns on its optional `agent-interop/v1` interface, paste the read token on the Lab page to load **sealed evidence** from completed experiments. James recomputes each record's SHA-256 under the [shared specification](docs/interop/agent-interop-v1/README.md) and shows the claims, runs, challenges, limits and provenance; a record that does not match is refused. With a separate proposal token you can send one proposal after reviewing its exact text and digest; the Lab only queues it for its operator and authorizes nothing. Tokens are never saved. [Interop details](docs/LAB.md#optional-evidence-interface-agent-interopv1).

An optional [Shepherd wallboard](docs/SHEPHERD.md) shows activity from a self-hosted local coding-agent hub. James reads the feed; it does not start agents or grant them control. Agent messages remain unverified assertions, and live-hub validation is pending.

[Connect the Lab](docs/LAB.md) · [Inspect its research claims](https://github.com/topherchris420/lop-nur-twin/blob/main/docs/RESEARCH_CLAIMS.md)

<a id="02-principle-of-operation"></a>
<a id="08-build-and-inspect"></a>

## Under the hood

A native **eframe/egui** interface, a Rust workspace, and small components with distinct responsibilities. James does not expose a shell or unattended action loop to the model.

| Component | Responsibility |
| --- | --- |
| [`james-desktop`](crates/james-desktop) | Setup, conversation, context, review, companion, and accessibility hooks |
| [`james-models`](crates/james-models) | Provider adapters, discovery, capabilities, and streaming |
| [`james-loopback`](crates/james-loopback) | Bounded local transport, timeouts, and cancellation |
| [`james-core`](crates/james-core) | Review, policy contracts, and supervision |
| [`james-platform`](crates/james-platform) | Screen capture, speech, and reviewed Windows input |
| [`james-lab`](crates/james-lab) | Read-only research snapshots and provenance labels; optional `agent-interop/v1` evidence client |
| [`james-agents`](crates/james-agents) | The Team: identities, hash-chained journal, scoped memory, bounded delegation, approvals, routines, recovery |
| [`james-interop`](crates/james-interop) | The canonical JSON and SHA-256 rule shared with the R.A.I.N. Lab |

### Build from source

Use **Rust 1.88+** for the full workspace. Windows needs MSVC build tools; Linux needs an OpenGL driver and `libxkbcommon-x11-0`.

```bash
git clone https://github.com/topherchris420/james.git
cd james
cargo run -p james-desktop --release --locked
```

These commands build the default branch. To try a feature branch, add
`--branch <branch-name>` to the clone command before the repository URL.

Run the checks used by the project:

```bash
cargo fmt --all -- --check
cargo test --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

With Ollama running, probe the adapter independently:

```bash
cargo run -p james-models --locked --example probe -- ollama --chat "Say hello"
```

The smaller library crates retain Rust 1.85 support. The Team's journal is an append-only, hash-chained JSON Lines file rather than the SQLite store the [architecture document](docs/ARCHITECTURE.md) proposed (ADR 009 explains why); an OS sandbox, MCP extensions and cloud models remain unbuilt.

<a id="06-verification-record"></a>

## Built in the open. Measured honestly.

| Evidence | What it establishes |
| --- | --- |
| **Recorded Linux sessions** | Real Ollama and llama.cpp chat, streaming, image requests, and failure paths in a container with a virtual display |
| **Package lifecycle checks** | Linux install, upgrade, and removal in a container; Windows/macOS/Linux package builds in CI |
| **Automated tests** | Application contracts, parsing, review/refusal paths, and headless GUI behavior on the tested commit and runner |
| **Still to validate** | Physical Windows/macOS use, real approved input into target apps, microphone workflows, screen readers, live Shepherd, and independent security assurance |

A green badge is a regression-check result, not a guarantee of model accuracy or everyday desktop reliability. The dated readiness assessment is an earlier release baseline; it is not a new score for preview.7.

[Validation ledger](docs/VALIDATION.md) · [Readiness assessment](docs/END_USER_READINESS.md) · [Platform matrix](docs/PLATFORM_SUPPORT.md) · [Acceptance scenarios](docs/ACCEPTANCE_TESTS.md)

<a id="07-failure-diagnosis"></a>

### Need a hand?

| If… | Try… |
| --- | --- |
| No model appears | Start the server, check the local port, and download or load a chat model. |
| Screen questions are unavailable | Select a model the server identifies as vision-capable. |
| A reply reaches the context limit | Start a fresh conversation, reduce attachments, or increase the server's context allowance. |
| Talk or Dictate is unavailable | Follow **Settings → Voice** and your platform's setup instructions. |
| Windows input is refused | Read the reason, capture a fresh screen, and recheck the target. Reconcile any unresolved action before continuing. |

[Full troubleshooting](docs/GETTING_STARTED.md#if-something-goes-wrong) · [Report a bug](https://github.com/topherchris420/james/issues/new/choose) · [Report a vulnerability privately](https://github.com/topherchris420/james/security/advisories/new)

<a id="09-open-engineering-work"></a>

## Make James better

The most useful contributions make a claim easier to check: a physical-device installation record, a reproducible voice or accessibility test, a real-server compatibility report, or a focused fix. Record the OS, James version, model/server versions, exact steps, and observed result — including failures.

[Independent testing kit](docs/independent-testing/README.md) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/ROADMAP.md) · [Source provenance](PROVENANCE.md) · [Changelog](CHANGELOG.md)

---

<div align="center">

**Your model. Your context. Your call.**

Built by [Vers3Dynamics](https://vers3dynamics.com/). Free to explore. [MIT licensed](LICENSE).

</div>
