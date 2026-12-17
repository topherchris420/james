# Request evidence and source references

James has shown evidence after a request since v0.4.0-preview.4. The
development build also lets you [review a draft](#review-before-sending)
and [inspect uncited matches](#when-a-model-copies-a-line).

Open **Add context** beside **Send** to attach a text file, an extractable PDF,
or selected workspace files. The composer shows what goes with the question
and lets you remove it before sending. In a narrow Companion window, open the
**Context** menu to see the attached items. James numbers the extracted text
and asks the model to cite locations such as `[S1:L2]` and `[S2:L4-L7]`.

Under the latest document answer, **Check the sources** lists recognized
references. Expand one to read the actual supplied lines. Unknown source IDs,
malformed references and nonexistent or reversed ranges are marked unresolved.
Up to the first 64 `[S…` attempts are inspected, with duplicate references
shown once, to bound work on untrusted model output. An answer with no
recognized references in that scan says so. A reference that locates real lines does
**not** establish that those lines support the claim, that the document is true,
or that the model has cited every factual claim. Check the text yourself.

## Review before sending

**Development build only.** Write a question and choose **Review** beside
**Send**, or **Tools → Review** in a narrow window. Opening the review makes
no model request. The previous answer's evidence stays available.

1. Check the model, server type and local port. James flags known remote
   models and warns if automatic playback could send the reply to Google
   Cloud speech. The server itself decides where inference runs.
2. Inspect the document lines, selected image or screenshot area and any
   shared Lab context. Expand **Prepared text** to read the instructions,
   context, earlier messages and question in order. The byte count covers
   message text. The provider can combine instructions and process images.
3. To ask without earlier turns, clear **Include earlier messages**. This
   keeps your conversation on screen. **Back to draft** and Esc keep this
   choice for the draft. Choose **Include again** to reverse it.
4. Select **Send this request**. James checks the prepared inputs again.
   If the model, shared context or other reviewed details changed, it stops
   and asks you to review again. **Send** in the composer and Ctrl+Enter
   (⌘ Return on Mac) still send a draft directly.

**Ask again** can use at most the number of earlier messages included with
the original question. Without its in-memory record, including after a
restart, retry uses no earlier messages. Files and screenshots need to be
reattached to a new question. New questions and spoken turns can use recent
history again. An enabled Lab connection can still share current context.
Excluding history from one request leaves your storage preference unchanged.

## When a model copies a line

**Development build only.** In the [plate experiment](GETTING_STARTED.md#try-the-plate-experiment),
Qwen repeated both lines without the requested references. It missed that
pitch and volume changed together. Open **Exact text matches** under **Check
the sources** and read the two lines. Use **Attach matching line** to ask a
follow-up about one of them.

| Source location | Text also present in the reply |
| --- | --- |
| S1, line 1 | Trial A: 220 Hz, soft. Sand formed a simple pattern. |
| S1, line 2 | Trial B: 440 Hz, loud. Sand formed a more intricate pattern. |

Try asking “What would you need to hold constant to isolate pitch?” Include
both observations if you have excluded earlier messages. [Test conditions
and results](VALIDATION.md#first-conversation-2026-12-17).

A match tells you which words also appear in the reply. It cannot show
why the model used them or whether the conclusion follows. The warning
stays visible and matches are excluded from exported citation results.
When the reference scan finds no references, James looks for up to four
whole lines, case sensitive after trimming outside whitespace. It checks
the first 512 eligible lines across the supplied sources. A line must have
at least 24 characters and fit within the answer's byte length. Paraphrases
and short lines can still be checked manually with **Read**.

## Follow up on a passage

**Development build only.** Under **Check the sources**, expand a located
reference and select **Attach cited lines**. If the model missed a passage or
provided no references, open **Read** beside the source name. Choose the
first and last line, check the preview, then use **Attach selected lines**.
James warns if the scan stopped before later citation candidates.

The excerpt is a new attachment made from the original snapshot. The file
on disk is never reopened. Its label records the original range and source
name. The next request numbers the excerpt from line 1 and assigns its own
source ID. The text stays in the document section, separate from your draft.
No message goes out until you send one. Review the other attachments and
conversation history too, as earlier answers can quote material outside the
selected range.

Forgetting request evidence does not remove an excerpt already attached to
the composer. Remove it there separately. A stopped or failed chat restores
the selected files and workspace snapshot for review. Check them before
sending another question. Voice questions and **Ask again** leave a typed
draft's files alone. Ongoing Lab sharing still applies when enabled.

## Inspect a request

Choose **Request evidence** in the conversation toolbar (**Options** in a narrow
Companion window), or **Inspect request and sources** below a document answer.
The window shows:

- Model, provider and local port at the time of the request.
- Prepared text messages, including instructions, included conversation history,
  selected sources, any opted-in Lab context, and the question.
- Source snapshots with line numbers, text byte counts and omitted-history count.
- Whether an image or screenshot region was selected; image pixels are excluded
  from this record. The existing image processing may crop, annotate and scale it.
- Pending, complete, incomplete or failed status, elapsed time and an interruption
  or error note when applicable. Completion means the stream ended normally,
  not that the answer is correct.

The record describes the **prepared request**. Provider adapters may join system
messages or encode images differently. A failed request may never reach the
server. James cannot prove the server processed the request or kept it local.

**Copy evidence JSON** explicitly copies the record, source text, answer and
reference results to the clipboard using schema `james-request-evidence/v1`.
This is useful for privately comparing models or documenting a failure. Review
it before sharing: it contains prompts and potentially sensitive document text.
It is not a signed attestation or a benchmark of model accuracy.

## Source scope and retention

Only the latest chat request has a record. It is held in process memory and is
never added to `session.json`, archived conversations or crash reporting by this
feature. It is replaced when James dispatches the next chat request and
cleared by a new guidance/action-proposal request, conversation change, deleting
all data, **Forget request evidence**, or exit. A rejected preflight leaves the
previous record intact. There is no secure-memory-erasure guarantee.

The model's answer may quote a source; that answer is ordinary conversation text
and follows your history setting. **Forget** removes the request record, not
the answer. Clipboard managers and model-server logs have separate retention.

Source IDs are local to one request. PDF line numbers refer to extracted text,
not PDF page numbers. Screenshots and Lab snapshots are not line-cited sources.
Documents remain single-question attachments: **Ask again** does not restore
previous documents or images. Reattach them for a source-based follow-up. Old
conversations may still display citation text, but their source snapshots are
not retained and are not presented as verified references.

## Context limits

James refuses a document if its JSON-encoded, numbered source message exceeds
32 KiB. It does not silently cut selected source text. When the model advertises
a context window, James checks fixed text against its existing heuristic:
three bytes per token, reserving a quarter of the window (up to 2,048 tokens) for
a reply. If the question plus fixed context alone exceeds that estimated budget,
James asks for shorter context or a larger-window model before launching a
request. Drafts and selections remain intact.

This is **not exact token counting** and does not account for image tokens.
Languages and model tokenizers differ. An unknown context window skips this
estimate; transport and per-message bounds still apply. Older conversation
messages are trimmed to the remaining budget (also capped at 240 KiB of
prepared request text to stay below the transport limit) and the record reports how many
were omitted.

## Find earlier work

In the development build, **Find** (Ctrl+F or ⌘F) searches the open
conversation for a phrase. Enter and Shift+Enter move through matching
messages. The query clears when you change conversations.

Open **History** and type in **Search conversation history**. Search runs only
against retained titles and messages on this computer. It is case-insensitive,
uses literal words (all words must match somewhere), and makes no model or
filesystem search request. Existing retention limits still apply.

## Validation scope

Automated fake-server and headless GUI tests exercise exact source transport,
provider system-message coalescing, invalid and missing references, Unicode and
blank lines, oversized-request refusal, completion/failure/interruption,
retention-index changes, forgetting, conversation changes, non-persistence and
history search. They test application behavior, not whether a real model follows
the citation instructions. Real local-model answer quality and physical Windows
and macOS usability still require independent trials.


## Plate experiment and document follow-ups (2026-12-16)

Development source based on `85ee805`. A Linux virtual display ran the native
desktop with an isolated profile. The offline walkthrough displayed both
numbered lines and updated the waveform and comparison when trial C changed.
The [capture](assets/james-first-investigation.png) shows the scripted example.

On the same virtual display, a separate profile connected to llama.cpp build
13361 serving SmolLM2 360M on loopback, with a 4,096-token context, seed 7
and temperature zero. The short film question produced a denial that the
pattern changed. With the added request to compare and cite both observations,
the model instead attributed the change to pitch alone. Both replies lacked
references and missed the confounding change in volume. James flagged the
missing references. Opening **Compare with the film** showed the example
separately and left the actual answer in place. These runs check the interface
and illustrate model error. They do not measure general model accuracy.

Reproduce the scripted GUI checks with
`cargo test -p james-desktop --locked investigation_flow`. They cover the
offline controls, manual sending, missing references, source reuse, draft
isolation, cancellation and recovery of the original bytes after a file edit.
Physical desktop and screen reader testing remain open.
