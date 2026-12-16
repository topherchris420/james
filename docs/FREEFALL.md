# Bring a Freefall task into James

*Development build, December 2026.* James can read tasks from a local
[Freefall](https://github.com/walidboulanouar/freefall) session. Pick a task,
inspect its notes, then ask a question such as “Which steps have evidence of
completion? Cite the notes and list what remains uncertain.” A text model is
enough. A vision model can also compare the notes with one screen image.

![James showing a Freefall frame from the plate experiment beside the selected task and notes](assets/freefall-review.png)

*Linux development build on a virtual display. Freefall captured the sample
experiment image. The two notes and the model name are test data.*

## Connect once for this conversation

1. Install Freefall separately. Use a trusted local installation with
   [MCP over HTTP](https://github.com/walidboulanouar/freefall/tree/9f629e494186bab87a19731037c3d03981a15d91#use-it-from-other-agents-mcp).
   To read an existing session, keep the Freefall app connected to its
   running server under the same account. A separate standalone session
   can have an empty task list.
2. Set `FREEFALL_MCP_TOKEN` in the Freefall server's environment to a fresh,
   random secret, for example a 64-character hex string from a password
   manager. Keep the value out of shell history, screenshots and chat.
   Start the local endpoint and confirm it is listening on the expected port.

   ```sh
   freefall mcp --http 127.0.0.1:8766
   ```

3. In James, open **Screen context → Freefall · tasks and screen**. Set
   **Freefall port** first, then paste the same secret into **Freefall token**.
   James accepts 32 to 512 visible ASCII characters without spaces. Clear
   your clipboard. James does not need any of Freefall's model keys.
4. Select **Read Freefall tasks**. This asks only for the session's tasks.
   The active task appears first when available. Switch tasks using the
   selector. Each task includes its reported state, origin, title and up to
   ten recent notes. A reported completion can be wrong.

**Treat the token as a control credential.** James restricts its own calls.
Anyone who obtains this token may be able to operate Freefall. A different
process on that port could collect it. Use **Forget Freefall** before changing
ports or stopping the server. Rotate the token if it may have been exposed.

## Review and ask

- For text, select **Include this task and its notes**. Changing the task
  clears the check. James flattens line breaks and invisible formatting
  within individual fields. The preview shows the text that will be attached.
- For a picture, select **Preview Freefall frame…**. **Freefall can start
  continuous screen capture, including the entire display, even when James
  requests only one frame.** Hide sensitive windows before confirming.
  Use **Request one frame and tasks** to replace the preview. James asks the desktop to
  minimize its window and waits three seconds for you to switch windows. Freefall
  chooses the image. It could be stale or include James and other windows.
  **Inspect pixels** enlarges the prepared image. Check it before selecting
  **Include this frame**. A selected James screenshot must be unchecked first.
- **Attach selection to draft** adds only the checked items to your existing
  draft. Check the attachments and model, then choose **Send**. Task text
  uses the same line references and [request evidence](REQUEST_EVIDENCE.md)
  as documents. The frame is a separate image attachment. It cannot be used
  as the target for a reviewed action. The usual file count, size and model
  limits apply. Stop or a failed send restores the draft attachments.
- **Discard Freefall preview** removes the snapshot. **Forget Freefall**
  also clears the token field. Changing or clearing conversations drops both.
  Remove any copies already attached to your draft separately. Sent text can
  remain in the latest request evidence until forgotten or replaced, and
  replies that quote it follow your chat history settings.

**Stop in James only cancels the read.** Stop capture in Freefall or shut down
its MCP server when finished. Check any separately running Freefall app as
well. James never runs a Freefall task, changes its mode or posts input.

## If a read fails

| Symptom | What to check |
| --- | --- |
| Denied or unreachable | Check that the trusted HTTP server is running on the selected port. Forget Freefall and enter the matching token again. |
| No tasks | Confirm the app and MCP process use the same session. Use **Read Freefall tasks** after changes. James never polls. |
| Cannot list tasks or share a frame | Check Freefall's local control socket permissions, app connection and screen permissions. In the tested revision the standalone Python display picker uses Windows or macOS APIs. On Linux use a connected capture client. |
| Unexpected response | Use the stateless Python MCP server. The WebSocket brain port, stdio transport and general MCP servers are unsupported. A failed refresh removes the old preview. |

## Development and verification

The Rust adapter uses `POST /mcp` on IPv4 loopback. Each read initializes
protocol `2025-06-18`, checks the returned name, version and tools capability,
sends the initialized notification and calls exactly one fixed tool with
empty arguments. James accepts JSON or one complete FastMCP SSE message.
The server name is a compatibility check. It cannot identify the process.

| Tool | Accepted response |
| --- | --- |
| `freefall_tasks` | A structured task list within 512 KiB |
| `freefall_observe` | Text metadata within 512 KiB plus a JPEG, 8 MiB total response, at most 4096 pixels per side. James re-encodes RGB pixels as PNG at up to 1600 pixels per side. |

Task snapshots allow up to 256 distinct positive IDs, 2 KiB per title,
ten notes per task and 24 KiB per formatted source. Each HTTP exchange
has a two-second connect limit, six-second idle limit and ten-second total
limit. The panel has no general tool runner.

Run the default fixtures from the James repository. To also test the
upstream server, use a separate Python 3.11+ environment with Freefall
[`9f629e4`](https://github.com/walidboulanouar/freefall/tree/9f629e494186bab87a19731037c3d03981a15d91)
and its pinned dependencies installed.

```sh
cargo test --locked -p james-desktop freefall
python scripts/test-freefall.py
```

The second command starts Freefall's MCP implementation on an ephemeral
loopback port with two synthetic tasks and a generated JPEG. It drives the
James interface and inspects a scripted model request. It uses no personal
screen, running Freefall app or model key. See the [validation log](VALIDATION.md).
