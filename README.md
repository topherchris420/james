<div align="center">

# James

### Intelligence. At your side.

**A desktop AI companion that runs on the model *you* choose,<br/>looks at what *you* share, and does only what *you* approve.**

[![Developer preview](https://img.shields.io/badge/preview-0.4.0--preview.8-997dc7?style=flat-square)](https://github.com/topherchris420/james/releases/tag/v0.4.0-preview.8)
[![MIT license](https://img.shields.io/badge/license-MIT-35343a?style=flat-square)](LICENSE)
[![Core CI](https://img.shields.io/github/actions/workflow/status/topherchris420/james/ci.yml?branch=main&style=flat-square&label=core%20CI)](https://github.com/topherchris420/james/actions/workflows/ci.yml)
[![Desktop CI](https://img.shields.io/github/actions/workflow/status/topherchris420/james/desktop.yml?branch=main&style=flat-square&label=desktop%20CI)](https://github.com/topherchris420/james/actions/workflows/desktop.yml)

**[Download the current preview ↓](https://github.com/topherchris420/james/releases/tag/v0.4.0-preview.8)** &nbsp;·&nbsp; **[Set up in 3 steps →](#get-started)** &nbsp;·&nbsp; [See what it does](#meet-your-desktop-companion) &nbsp;·&nbsp; [Build from source](#build-from-source)

Windows · macOS · Linux &nbsp;/&nbsp; Native Rust &nbsp;/&nbsp; No account. No telemetry. Free.

<a href="https://cdn.jsdelivr.net/gh/topherchris420/james@9e00b7ee1796940b8ce371169449f3b77501d51f/docs/assets/marketing/james-live.mp4"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/marketing/james-live.jpg" /><img src="docs/assets/marketing/james-live.webp" alt="James × Freefall. Watch with sound as James reads a selected button and follows its change from Match levels to Run comparison." width="896" /></picture></a>

<a id="can-you-see-a-sound"></a>

**Can you see a sound?** &nbsp; **[▶ Watch the film with sound](https://cdn.jsdelivr.net/gh/topherchris420/james@9e00b7ee1796940b8ce371169449f3b77501d51f/docs/assets/marketing/james-live.mp4)** · [Download MP4](https://github.com/topherchris420/james/raw/9e00b7ee1796940b8ce371169449f3b77501d51f/docs/assets/marketing/james-live.mp4) · [Visual transcript](docs/assets/marketing/README.md#can-you-see-a-sound) · 48.5 s · 1080p

<sub>The silent preview shows James reading a button as its label changes. The full film opens with illustrated sand patterns and a scripted chat, then shows the <a href="docs/FREEFALL.md#live-guide">Freefall live guide</a> running in the development build. Preview.8 includes the James side of live guidance; the Freefall companion and a compatible local vision model are separate installs. The film is not a test of the packaged setup. <a href="docs/FREEFALL.md#connect-once-for-this-conversation">See the separate Freefall setup</a>.</sub>

</div>

<br/>

## Hello. Meet James.

James is a friendly app that lives on your desktop and lets you **chat, talk, show it your screen, and hand it documents** — using an AI model that runs on **your own computer**.

No subscription. No sign‑up. No data quietly heading off to a James server, because there isn't one.

You pick the brain. James brings the eyes, ears, and manners.

<div align="center">
<img src="docs/assets/james-conversation.png" alt="Recorded James desktop conversation on Linux, with Gemma 3 4B served by Ollama. The interface shows conversation, screen context, computer control, Lab and settings navigation." width="1000" />

<sub>A real capture from the 12 October 2026 Linux validation session (the interface predates preview.5). The model's answer is a demonstration, not a verified scientific finding. <a href="docs/VALIDATION.md#end-user-release-session-2026-10-12">Read the session record</a>.</sub>
</div>

<br/>

> [!NOTE]
> **James is a developer preview (v0.4.0‑preview.8).** It's young, it's honest about it, and it's improving fast. Some features are checked by automated tests only and haven't yet been used by a person on a physical Windows or macOS machine. [The fine print](#the-fine-print) spells out exactly what's been proven and what hasn't.

<a id="03-first-operation"></a>

## Get started

### Three steps. Zero accounts.

You need just three things: **James**, a **model server** (the free app that runs the AI), and a **model** (the AI itself).

<details>
<summary><b>🤔 Wait — what's a "model server"?</b></summary>
<br/>

Think of it like a record player. The **model** is the record — the actual AI. The **model server** is the player that spins it. **James** is the comfy room where you sit and listen.

James doesn't ship with a model. That's on purpose: you choose which one to use, and you can swap it anytime. [Ollama](https://ollama.com/download) and [LM Studio](https://lmstudio.ai/) are both free and friendly places to start.

</details>

#### ① Download James

Grab the package for your computer from **[v0.4.0‑preview.8](https://github.com/topherchris420/james/releases/tag/v0.4.0-preview.8)**.

| Your computer | Download this |
| --- | --- |
| 🪟 Windows 10/11, x64 | `James-0.4.0-preview.8-windows-x64-setup.exe` or `…-portable.exe` |
| 🍎 macOS 11+, Apple silicon or Intel | `James-0.4.0-preview.8-macos-universal.zip` |
| 🐧 Ubuntu 22.04+, Debian 12+, Mint 21+, x64 | `james_0.4.0-preview.8_amd64.deb` |
| 🐧 Other Linux x64, glibc 2.35+ | `James-0.4.0-preview.8-linux-x86_64.tar.gz` |

<details>
<summary>Good to know before you install</summary>
<br/>

Verify your download against `SHA256SUMS.txt` before opening it. Windows packages are unsigned, and the Mac app is not notarized. If your device warns or blocks James, stop and leave its protections on. Build attestations verify origin, not software safety. **Windows ARM has no native package** yet; an [earlier x64 build was tried under emulation](docs/VALIDATION.md#windows-arm64-desktop-rehearsal-2026-12-01). [Installation details](docs/INSTALLER.md) · [Platform support](docs/PLATFORM_SUPPORT.md).

</details>

#### ② Start a model server

The easiest path: install **[Ollama](https://ollama.com/download)**, leave it running, and download the model from our recorded demo:

```bash
ollama pull gemma3:4b
```

Prefer clicking to typing? Load a model in **LM Studio** and switch on its **Developer** server. Already have a model? Use it, as long as your server offers a supported chat API. (Want to ask about your screen? Pick a model that can read images.)

| Server | Default port | How well it's been tested |
| --- | --- | --- |
| [Ollama](https://ollama.com/) | `11434` | Recorded real chat, streaming, image requests, and failure handling on Linux |
| [LM Studio](https://lmstudio.ai/) | `1234` | Protocol fixtures and a limited marker experiment; full real-server validation still open |
| [llama.cpp](https://github.com/ggml-org/llama.cpp/tree/master/tools/server) | `8080` | Recorded real chat, streaming, image requests, and failure handling on Linux |

<sub>Servers that require a login aren't supported yet. Other OpenAI-compatible servers may work, but no promises.</sub>

#### ③ Say hello 👋

Open James and follow the friendly five-step setup:

**Welcome → Model app → Connect → Test message → Screen permissions**

Then try this little warm-up:

1. Ask a question — anything.
2. Peek at which model answered.
3. Ask for something long, then hit **Stop**. (Satisfying, right?)
4. Attach a document, or preview a screenshot before you share it.
5. When you're ready, set up voice and chat history in **Settings**.

If James can't find your server, pick it and its port in **Settings**, then choose a model.

**[→ The complete first-run guide](docs/GETTING_STARTED.md)**

<details>
<summary>Building from source? A few extras are waiting for you.</summary>
<br/>

Choose **Find a running model** to skip the walkthrough, or **Use a different port** in Connect. Decide whether to keep chats before your first question. Recheck a model any time under **Settings → Test this connection**. These changes are [unreleased](CHANGELOG.md#unreleased).

**No model yet? Try the film's experiment anyway.** In the [development build](#build-from-source), choose **Try without a model** on the welcome screen. Read two observations and design a third trial. After setup, **Load sample question** lets you compare your own model's reasoning with the film. [See the walkthrough](docs/GETTING_STARTED.md#try-the-plate-experiment).

</details>

**New to local AI?** We'd love your help. [Volunteer to test first-time setup](https://github.com/topherchris420/james/issues/45) — if you join, wait for the coordinator's download before installing or reading the setup guide.

<a id="01-the-apparatus"></a>

## Meet your desktop companion

### Small helper. Big range.

<table>
<tr>
<td width="50%" valign="top">

### 💬 Think out loud
Stream answers from your chosen model. Stop a reply, ask again, copy the chat, or search your saved history — all on your machine. In the development build, **Ctrl+F / ⌘F** finds any message.

</td>
<td width="50%" valign="top">

### 👀 Show, don't tell
Capture your screen *when you ask*, check the preview, select a region, and ask a vision-capable model about it. **Guide me** turns it into numbered steps and a checklist you tick off.

</td>
</tr>
<tr>
<td valign="top">

### 📄 Bring your files
Attach text, PDFs with selectable text, and supported images — up to eight at once, reviewed before sending. Answers point to exact lines. (Scanned PDFs need OCR first.)

</td>
<td valign="top">

### 🎙️ Just talk
**Talk**, **Dictate**, and read‑aloud. Live Talk handles follow-ups and lets you interrupt a spoken reply with the Talk shortcut. Voice setup depends on your platform.

</td>
</tr>
<tr>
<td valign="top">

### ⚡ Instant actions <sub>new in preview.7</sub>
On Windows, type or say "press enter", `type "hello"` or "click at 640, 400" and James understands it on its own — no model needed — then shows it for your review.

</td>
<td valign="top">

### 🛡️ A careful pair of hands
On Windows, review one proposed click, key, or text entry before it happens. The review card warns you in plain words before a send, a payment, a terminal command or a sign-in.

</td>
</tr>
<tr>
<td valign="top">

### 🧭 Live screen guidance <sub>development build</sub>
[Start a Freefall live guide](docs/FREEFALL.md#live-guide). Choose an area, type or say a goal, and get hints as the app changes. Drag over a detail to help the model read it. Pause or change course mid-answer.

</td>
<td valign="top">

### 🤝 A team for bigger jobs <sub>preview.6</sub>
Four assistants — Coordinator, Researcher, Writer, Reviewer — split up a task inside a folder you choose. Nothing is written until you approve the exact content. [Meet the Team](#a-team-at-your-side).

</td>
</tr>
</table>

<a id="what-preview7-adds"></a>
<a id="what-preview6-adds"></a>
<a id="what-preview5-adds"></a>
<a id="what-preview4-adds"></a>
<a id="on-main-after-preview4-unreleased"></a>

## Say hi to the octopus. 🐙

Click **Octopus** in the toolbar and a small, sculpted friend floats onto your desktop. It rests in lavender. It watches a brass hourglass while your timer runs. It lifts a handbell when time's up. Click its portrait — or focus **Wave hello** and press Space — and it waves back. Because everyone deserves a coworker who waves.

<p align="center">
<img src="docs/assets/james-octopus.webp" alt="Three Linux captures of the floating companion. A lavender octopus at rest, a blue octopus watching the countdown, and a coral octopus holding a bell after the timer finishes." width="900" />
</p>

<p align="center"><sub>Timers, reminders, and the compact conversation view need James to stay open.</sub></p>

## Ask. Inspect. Decide.

<p align="center">
<img src="docs/assets/marketing/james-inspect.webp" alt="Ask. Inspect. Decide. A closer look at every answer. Concept artwork of three translucent glass document layers on graphite." width="1200" />
</p>

### Don't just trust the answer. Check it.

Models are clever. They're also confident when they shouldn't be. James is built so you can look behind every reply.

- **📎 Bring the source.** Attach a document or preview workspace text files. James numbers every line and asks the model to cite them.
- **🔍 Check the reference.** Open **Check the sources** to read the exact lines. Missing or invalid references get flagged. (A valid line number still doesn't prove the claim is true — that part's on you.)
- **🧾 Inspect the request.** **Request evidence** shows the model, the prepared messages, source snapshots, any history that was left out, and whether the reply finished. Copy it or forget it — it stays in memory and is never saved with chat history.

**Try it:** drop two versions of the same document into a blank chat *(development build)* and expand **Compare text locally**. James highlights the changed lines — no model involved. Want a second opinion? Choose **Compare sources** and open **Review** to see exactly what will be sent. [Walk through it](docs/GETTING_STARTED.md#compare-two-documents).

> In our [sample experiment](docs/REQUEST_EVIDENCE.md#when-a-model-copies-a-line), a small local model repeated both observations but missed a crucial detail: the louder note was also higher. That's exactly why checking the lines matters.

<sub>Source attachments belong to one question — reattach them for a source-based follow-up. [How request evidence works](docs/REQUEST_EVIDENCE.md) · [Connect your model](docs/GETTING_STARTED.md#if-you-built-the-latest-source) · [Linux test results](docs/VALIDATION.md#first-conversation-2026-12-17)</sub>

<a id="04-human-control-of-computer-input"></a>

## Your context. Your call.

### Privacy isn't a setting. It's the starting point.

<table>
<tr>
<td width="33%" valign="top">

**🏠 Stays local**<br/>
James talks to model, Lab, Freefall and Shepherd servers on *this* computer only.

</td>
<td width="33%" valign="top">

**✋ You choose what's shared**<br/>
Screenshots happen only when you ask. Nothing goes to the model until you hit send.

</td>
<td width="33%" valign="top">

**🙈 No James telemetry**<br/>
No analytics. No automatic crash uploads. No automatic update checks.

</td>
</tr>
</table>

<details>
<summary><b>The details, in plain words</b></summary>
<br/>

| Boundary | What it means in practice |
| --- | --- |
| **Local model connection** | Model, Lab, Freefall and Shepherd connections use loopback addresses on this computer. A separately running server can still relay to the cloud — check its configuration. |
| **Selected context** | Screenshots are captured on request. Text, images, and documents go to the model when you submit them or request guidance. Capturing a preview alone does not send it. |
| **Freefall capture** *(development build)* | Reading tasks requests no image. Previewing a frame can start continued capture in Freefall. Live guide automatically shares the changing selection with your model for up to three minutes. Stop capture separately in Freefall or shut down its MCP server. |
| **Optional cloud speech** | Google Cloud Text-to-Speech sends text selected for playback to Google on Windows/macOS. It's opt-in; platform speech is the default. The API key is stored locally without encryption. |
| **Local history** | Saved conversations and preferences live in a local `session.json`. History can be turned off. Local files are not encrypted against another process with the same user access. |
| **One reviewed Windows input** | You review the exact proposed input. **Allow once** starts a countdown; expiry, intent-record, and target checks gate dispatch. Then you inspect the result. Anything dangerous needs an extra tick, and a model can't propose typing a destructive shell command. |
| **No James telemetry** | Model-server logs, cloud speech, and links you choose to open have their own data handling. |

**Control has limits, and we'd rather tell you now.** James is not an OS sandbox. A target window can change after capture, input can have irreversible effects, and Esc cancels only while James has focus — there's no system-wide emergency key. Interrupted actions are shown to you to sort out and are never retried automatically. Guidance, spoken replies, and a second model's advisory review can never authorize input.

Windows typing **Undo**, when offered, expires after ten minutes and attempts backspaces against a rechecked target. Intervening edits can make restoration incorrect. It doesn't reverse clicks, submissions, or other effects.

[Security and storage details](SECURITY.md) · [Supervision contract](docs/SUPERVISION.md)

</details>

<a id="05-research-connection"></a>

## A team at your side

### Four minds. One folder. Your final say.

Open **Team** (**Ctrl+7**), pick a workspace folder, and hand a task to the **Coordinator**. It can pass pieces to the **Researcher** (reads and quotes files), the **Writer** (drafts and proposes files), and the **Reviewer** (has James check every `[path:line]` citation). Each uses the model you chose in Settings, and every move must come from a short, closed list that James's own code checks.

| You stay in control | How |
| --- | --- |
| **Nothing is written without you** | A proposed file shows its exact content and SHA-256. **Approve this exact change** applies it only if the file hasn't changed since. |
| **Bounded delegation** | Two levels deep, four sub-tasks per task, no assistant twice on one chain, and each sub-task's budget comes out of its parent's. |
| **Memory you can read** | Each note shows who can see it, who wrote it, and which files it came from. **Forget** deletes its words. |
| **A record you can check** | Every step is a hash-chained journal entry, verified each time James opens it. After a restart, interrupted work waits for you. |
| **Stop any time** | Cancel stops a task and everything below it, including a reply in progress. Pause holds the whole team. |

Try it with no model server at all:

```bash
cargo run -p james-agents --example team_demo -- --approve
```

<sub>Honest note: with small local models (Qwen2.5 1.5B and 3B through llama.cpp) the team did **not** finish the demonstration task — but the limits held and nothing was written. Results depend on your model. [Recorded runs and limits](docs/TEAM.md#demonstration-a) · [Team guide](docs/TEAM.md)</sub>

## A window into the lab

Connect James to a locally running [R.A.I.N. Lab](https://github.com/topherchris420/lop-nur-twin) — **Recursive Architecture for Intelligent Nexus** — to see research status with clear labels for what was observed, simulated, replayed, or only hypothesized. Sharing a Lab snapshot with chat is opt-in and previewed first.

<details>
<summary>Sealed evidence, proposals, and the Shepherd wallboard</summary>
<br/>

*New in preview.6:* when the Lab's operator enables its optional `agent-interop/v1` interface, paste the read token on the Lab page to load **sealed evidence** from completed experiments. James recomputes each record's SHA-256 under the [shared specification](docs/interop/agent-interop-v1/README.md) and shows the claims, runs, challenges, limits and provenance; a record that doesn't match is refused. With a separate proposal token you can send one proposal after reviewing its exact text and digest; the Lab only queues it for its operator and authorizes nothing. Tokens are never saved. [Interop details](docs/LAB.md#optional-evidence-interface-agent-interopv1).

**Experimental in development builds:** the [NOCA audit receipt](docs/interop/noca-audit-v1/README.md) turns an explicitly supplied event export into a count-only, unverified receipt for the Lab. It does not enable live remote computer control.

An optional [Shepherd wallboard](docs/SHEPHERD.md) shows activity from a self-hosted local coding-agent hub. James reads the feed; it doesn't start agents or grant them control. Agent messages remain unverified assertions, and live-hub validation is pending.

Picking up a **Freefall** task *(development build)*: read a local Freefall task and its notes, inspect an optional screen image, choose what to attach, and ask James to cite the notes. [Connect Freefall](docs/FREEFALL.md).

</details>

[Connect the Lab](docs/LAB.md) · [Inspect its research claims](https://github.com/topherchris420/lop-nur-twin/blob/main/docs/RESEARCH_CLAIMS.md)

<div align="center">
<br/>
<img src="docs/assets/marketing/james-hero.webp" alt="James. Intelligence. At your side. Your model. Your context. Your call. A lavender octopus on a soft white background." width="1200" />

<sub><i>Concept artwork. <a href="docs/assets/marketing/README.md">Artwork provenance</a>.</i></sub>
</div>

<a id="06-verification-record"></a>

## The fine print

### Built in the open. Measured honestly.

We'd rather under-promise. Here's exactly where James stands.

| Evidence | What it establishes |
| --- | --- |
| ✅ **Recorded Linux sessions** | Real Ollama and llama.cpp chat, streaming, image requests, and failure paths in a container with a virtual display |
| ✅ **Package lifecycle checks** | Linux install, upgrade, and removal in a container; Windows/macOS/Linux package builds in CI |
| ✅ **Automated tests** | Application contracts, parsing, review/refusal paths, and headless GUI behavior on the tested commit and runner |
| ⏳ **Still to validate** | Physical Windows/macOS use, real approved input into target apps, microphone workflows, screen readers, live Shepherd, and independent security assurance |

Instant actions and review-card cautions (preview.7) are checked by automated tests on the Windows CI runner but haven't yet been used by a person on a physical machine. Team automation depends on your model and isn't independently validated on real workflows. A green badge is a regression-check result, not a guarantee of model accuracy or everyday reliability. The dated readiness assessment is an earlier release baseline, not a new score for preview.7.

[Release notes](CHANGELOG.md#040-preview8--2026-12-18) · [Validation ledger](docs/VALIDATION.md) · [Readiness assessment](docs/END_USER_READINESS.md) · [Platform matrix](docs/PLATFORM_SUPPORT.md) · [Acceptance scenarios](docs/ACCEPTANCE_TESTS.md) · [Code signing policy](docs/CODE_SIGNING_POLICY.md)

<details>
<summary>What's new in recent previews</summary>
<br/>

**preview.8** — Compare two documents locally, find passages in saved conversations, and review the exact material before sending. Freefall live guidance is available with separate setup. [Changelog](CHANGELOG.md#040-preview8--2026-12-18).

**preview.7** — **Instant actions**: type or dictate "press enter", `type "hello"` or "click at 640, 400" and James reads it itself, with no model, then shows it for review. **Plain-language cautions** on the review card before a send, a payment, a terminal command or a sign-in, with an extra tick required for anything dangerous. A model can no longer propose typing a destructive shell command, and an unreadable saved session is kept instead of overwritten. Windows only for input. [Changelog](CHANGELOG.md#040-preview7--2026-12-15).

**preview.6** — The interactive sculpted octopus with timer, reminders and a wave; **Team (Ctrl+7)** with four bounded assistants, scoped memory, inspected tasks, and exact-content file approval; and **Lab evidence interoperability** for compatible, explicitly enabled R.A.I.N. Lab instances. These features remain experimental. [Full changelog](CHANGELOG.md) · [Team guide](docs/TEAM.md) · [Lab guide](docs/LAB.md).

**preview.5** — Live Talk follow-ups, optional Google Cloud speech on Windows/macOS, multiple attachments, **Check it worked** for guidance, and guarded typing Undo on Windows. Step checks are advisory; Undo is a one-shot backspace attempt, not a general rollback.

</details>

<a id="07-failure-diagnosis"></a>

## Need a hand?

| If… | Try… |
| --- | --- |
| No model appears | Start the server, check the local port, and download or load a chat model. |
| Screen questions are unavailable | Select a model the server identifies as vision-capable. |
| A reply hits the context limit | Start a fresh conversation, reduce attachments, or raise the server's context allowance. |
| Talk or Dictate is unavailable | Follow **Settings → Voice** and your platform's setup instructions. |
| Windows input is refused | Read the reason, capture a fresh screen, and recheck the target. Sort out any unresolved action before continuing. |

[Full troubleshooting](docs/GETTING_STARTED.md#if-something-goes-wrong) · [Report a bug](https://github.com/topherchris420/james/issues/new/choose) · [Report a vulnerability privately](https://github.com/topherchris420/james/security/advisories/new)

<a id="02-principle-of-operation"></a>
<a id="08-build-and-inspect"></a>

## Under the hood

### Native. Rust. Refreshingly small pieces.

A native **eframe/egui** interface on a Rust workspace, split into small components that each do one job. James never hands the model a shell or an unattended action loop.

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

These commands build the default branch. To try a feature branch, add `--branch <branch-name>` to the clone command before the repository URL.

Run the same checks the project uses:

```bash
cargo fmt --all -- --check
cargo test --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

With Ollama running, probe the adapter on its own:

```bash
cargo run -p james-models --locked --example probe -- ollama --chat "Say hello"
```

<sub>The smaller library crates keep Rust 1.85 support. The Team's journal is an append-only, hash-chained JSON Lines file rather than the SQLite store the [architecture document](docs/ARCHITECTURE.md) proposed (ADR 009 explains why); an OS sandbox, MCP extensions and cloud models remain unbuilt. Read more about the [experience design](docs/EXPERIENCE_DESIGN.md).</sub>

<a id="09-open-engineering-work"></a>

## Make James better

The most useful contributions make a claim easier to check: a physical-device installation record, a reproducible voice or accessibility test, a real-server compatibility report, or a focused fix. Note your OS, James version, model and server versions, exact steps, and what happened — failures very much included.

[Independent testing kit](docs/independent-testing/README.md) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/ROADMAP.md) · [Source provenance](PROVENANCE.md) · [Changelog](CHANGELOG.md)

---

<div align="center">

### Your model. Your context. Your call.

**[Download James](https://github.com/topherchris420/james/releases/tag/v0.4.0-preview.8)**

Made with care by [Vers3Dynamics](https://vers3dynamics.com/). Free to explore. [MIT licensed](LICENSE). 🐙

</div>
