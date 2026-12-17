# Getting started with James

James is a desktop companion that talks to an AI model running on your own
computer. You can chat with it, show it your screen when you choose, and talk to
it out loud. Model connections go to a model app on the same computer. Optional
Google Cloud Text-to-Speech on Windows/macOS sends text selected for playback
to Google; platform speech remains the default local path. A model server can
also relay to remote inference, so check its configuration.

This guide takes about 15 minutes, most of it waiting for a model to download.
No terminal is needed if you use LM Studio.

- [What you need](#what-you-need)
- [1. Install James](#1-install-james)
- [2. Get a model app and a model](#2-get-a-model-app-and-a-model)
- [3. Set up James](#3-set-up-james)
- [4. Things to try](#4-things-to-try)
- [If something goes wrong](#if-something-goes-wrong)
- [Your data and privacy](#your-data-and-privacy)
- [Updating and uninstalling](#updating-and-uninstalling)
- [Getting help](#getting-help)

> James 0.4.0 is a **developer preview**. It has been tested with real model
> apps on Linux and an earlier Windows build was tried under ARM64 emulation.
> See [what has been verified](END_USER_READINESS.md).

## Try the plate experiment

**Development build only.** Before installing a model, choose **Try without a model**
on the welcome screen. The two sand patterns illustrate the fictional notes in
the film. The answer is scripted. The exercise makes no model request and
leaves your chat history and setup progress alone.

1. Select **Check the cited lines**. Which two settings changed together?
2. In **Design trial C**, try 440 Hz at soft volume. Compare C with A.
   Now try 220 Hz at loud volume and compare C with B. Both pairs vary pitch
   while keeping volume fixed. The waveform illustrates your settings.
   James does not predict a third pattern.
3. Choose **Back to setup** to connect your own model.

![James on Linux showing both observations and trial C set to 440 Hz at soft volume](assets/james-first-investigation.png)

After setup, open an empty conversation and choose **Load sample question**.
In a small window, use **Add context** and **Try the plate experiment**.
Start with a blank draft and no other selected context. Inspect
`plate-notes.txt`, edit the question if you like, then choose **Review**.
Open **S1** to read both observations. Choose **Send this request** when ready.
The usual model privacy and history settings apply. A model may miss the
change in volume or cite nothing. Under **Check the sources**, open **Read S1**
to see the original lines or **Compare with the film** to reveal the scripted
answer separately. [How to use an excerpt in a follow-up](REQUEST_EVIDENCE.md#follow-up-on-a-passage).

## What you need

- **Windows 10 or 11** (64-bit), **macOS 11 or newer** (Apple silicon or Intel),
  or **64-bit Linux** such as Ubuntu 22.04, Debian 12, Linux Mint 21 or newer.
- **At least 8 GB of memory.** 16 GB makes answers noticeably faster. A
  graphics card helps a lot; without one, long answers can take minutes.
- **About 5 GB of free disk space** for a model.
- An internet connection to download James and a model. After that, use a
  locally running model and keep cloud speech off for an offline setup.

## 1. Install James

Download James from the [**Releases page**](https://github.com/topherchris420/james/releases).
Open the newest release and, under **Assets**, pick the file for your computer.

James is free and open source, but its downloads are **not code-signed yet**.
Your computer will warn you the first time you open it. The steps below show
how to get past that warning.

<details>
<summary><b>Optional: check that your download is genuine</b></summary>

- Compare its SHA-256 checksum with the line for that file in `SHA256SUMS.txt`
  on the same release page. On Windows, run `Get-FileHash <file>` in PowerShell;
  on a Mac or Linux, `shasum -a 256 <file>`.
- With the [GitHub CLI](https://cli.github.com/), `gh attestation verify <file>
  --repo topherchris420/james` confirms the file was built by this project's
  release workflow.

</details>

### Windows

1. Download **`James-…-windows-x64-setup.exe`**.
2. Open it. If **Windows protected your PC** appears, choose **More info**, then
   **Run anyway**.
3. Choose **Install**. James installs for your account only; you won't be asked
   for an administrator password.
4. Open **James** from the Start menu.

Prefer not to install anything? Download **`James-…-windows-x64-portable.exe`**
instead and open it directly.

### Mac

1. Download **`James-…-macos-universal.zip`** and open it.
2. Drag **James** into your **Applications** folder.
3. Open James. When macOS says it could not verify James, choose **Done**.
4. Open **System Settings → Privacy & Security**, scroll down, and choose
   **Open Anyway** next to the message about James. Confirm, and James opens.
   On macOS 14 and earlier you can instead Control-click James in Applications
   and choose **Open**.

You only need to do this once per version.

### Linux

- **Ubuntu, Debian, Linux Mint and similar:** download **`james_…_amd64.deb`**
  and open it with your software installer, or run
  `sudo apt install ./james_…_amd64.deb` in the folder you downloaded it to.
  Then open **James** from your applications menu.
- **Other distributions:** download **`James-…-linux-x86_64.tar.gz`**, extract
  it, and run `./install.sh` inside the folder. This installs James for your
  account only. James needs OpenGL and `libxkbcommon-x11` (install them with
  your package manager if James does not start).

## 2. Get a model app and a model

James doesn't include an AI model itself. A free model app runs the model, and
James talks to it. Pick **one**. James's setup screen shows these same steps for
your system.

### LM Studio (easiest, no terminal)

1. Download and install [LM Studio](https://lmstudio.ai/). On Linux it is an
   AppImage: allow it to run as a program, then open it.
2. In LM Studio, search for a model and download it. A good first choice is
   **Gemma 3 4B**: about 3 GB, small enough for most computers, and it can read
   pictures, which James uses for screen questions.
3. Load the model.
4. Open LM Studio's **Developer** tab and switch the server on, so its status
   says Running. Leave LM Studio open while you use James.

### Ollama

1. Download and install [Ollama](https://ollama.com/download). On Windows and
   Mac it runs in the background (system tray or menu bar); on Linux, follow the
   instructions on that page.
2. Get a model. On Windows and Mac, choose **gemma3:4b** in the Ollama app's
   model menu and send it a message to download it. Or, on any system, run this
   in a terminal:

   ```text
   ollama pull gemma3:4b
   ```

Ollama can also list *cloud* models (names ending in `-cloud`) that run on
Ollama's servers. James marks them "runs elsewhere" and never picks one for you.

Other model apps work too: anything that offers an OpenAI-compatible server on
your computer, such as llama.cpp's `llama-server`.

## 3. Set up James

Open James. The first time, it walks you through five short steps. Your
progress is saved after each one, so you can close James and come back.

### If you built the latest source

The following controls are new since the preview.7 download.

- Want to look around before setting up a server? Choose **Try without a
  model** for the [plate experiment](#try-the-plate-experiment).
- Choose **Get started** for instructions specific to **LM Studio**, **Ollama**
  or **llama.cpp**. When you choose **My model app is running**, James checks
  that app's usual port. For an OpenAI-compatible server on this computer,
  choose **Other server** to go straight to port setup.

- If your model app is already running, choose **Find a running model**.
  James checks model lists on this computer without sending a chat message.
  Select the server and model you want. **Other ports checked** shows why
  other apps did not answer. **Stop** cancels a search.
- For a custom port, open **Use a different port** in Connect or Settings.
  Pick the app, enter its port and choose **Discover models**. If the app
  cannot list models, enter its exact model ID and choose **Save**. A new
  search leaves your selected model in place until you choose another.
- Check the model name and any **runs elsewhere** warning before sending.
  Choose **Next: say hello**, then **Send a test message**. Later, expand
  **Test this connection** in Settings to repeat the greeting without
  adding it to chat history or replacing the last answer's request evidence.
- On the last step, clear **Keep my conversations on this computer** to use
  memory-only chat. Changing this also removes earlier saved chats from the
  active session on a successful save. Team data, recovery copies and the
  model app's own logs are separate.
- Choose **Finish setup**. Select **Summarize notes** or another starter,
  add your own details, then choose **Send**. Starters never send by themselves.

### If you downloaded preview.7

<p align="center"><img src="assets/james-welcome.png" alt="Earlier Welcome screen showing the Get started button and the screen-sharing and input review introductions." width="760" /></p>

1. **Welcome** — what James is and isn't. Choose **Get started**.
2. **Get a model app** — the steps above, for your system. When your model app
   is running, choose **My model app is running**.
3. **Connect** — James checks the usual ports of LM Studio (1234), Ollama
   (11434) and llama.cpp (8080) on this computer only. It shows the model it
   chose and what the model app says that model can do.

   <p align="center"><img src="assets/james-connect.png" alt="Step 3, Connect: Connected to Ollama on port 11434. James will use gemma3:4b, which can read images, has a 4096-token context window and is loaded, according to Ollama." width="760" /></p>

4. **Say hello** — James sends a built-in greeting, not your draft, chat
   history, files or screenshot. Your model app decides where the request
   runs. If it identifies the model as remote, James warns you before sending.
   When you see “It works,” your model answered. The first answer can take a
   minute; the test reply is not kept in your conversation. If you skip the
   test, the connection is not yet verified.

   <p align="center"><img src="assets/james-test-message.png" alt="Step 4, Say hello: the reply 'Of course, let's get started!' and 'It works. gemma3:4b answered in 16 seconds.'" width="760" /></p>

5. **Screen and safety** — how screenshots, permissions and (on Windows)
   reviewed clicks work. You can take a practice screenshot. Choose
   **Finish setup**.

If your model app uses a different port, or James can't find it, choose **Skip
setup and use Settings**, pick your **Model app**, enter the **Port on this
computer**, press **Discover models** and pick a model. You can run the guided
setup again from **Settings → Help, updates and about**.

## 4. Things to try

### Compare two documents

**Development build only.** Try two versions of a meeting plan. In the
first, write “We meet in room 402 on Friday at 11.” In the second, change
the room to 407 and leave the day and time alone. Save each as a text file.

1. Open a blank conversation and drop both files onto James together.
   Click a file name to inspect the copy James loaded. Use the numbered
   buttons to switch files, **Remove** to drop one, or **Done** to return.
2. Expand **Compare text locally**. You should see 402 and 407 highlighted,
   with the file names and line numbers. This works without a model after
   **Skip setup and use Settings**. For longer revisions, move between
   changes with **Next change** and **Previous change**.
3. If you have a model connected, choose **Compare sources**. Open **Review**
   beside **Send** (under **Tools** in a narrow window). Check the model and
   source order. **Prepared text** shows the instructions and messages.
4. Choose **Send this request**. Under **Check the sources**, look for the
   two different rooms. Open a reference to check the source line. If the
   model missed it, expand **Read** and attach that passage to a follow-up.

The local comparison uses exactly two selected text sources in request
order. It compares extracted lines, ignoring line endings and original
document formatting. A single changed line highlights the span between
its common beginning and end. Large differences may group matching lines
together. The preview shows up to 12 lines per side of a change and tells
you when there is more. Open the full source to read the rest.
[See how a small model handled this example](VALIDATION.md#comparing-two-documents-2026-12-17).

When you ask a follow-up, clear **Include earlier messages** in Review to
keep the earlier conversation out of that question. Reattach any source you
want the model to use. [How review and retries work](REQUEST_EVIDENCE.md#review-before-sending).

You can drop up to eight files per question. If any file fails, the whole
drop is rejected and your previous selection stays in place. Use UTF-8 text,
PDFs with extractable text, PNG, JPEG or WebP. Each file must be at most
16 MiB. Extracted text is limited to 24 KiB per file and 96 KiB total.
Prepared images share a 16 MiB limit. A model with a small context window
may need shorter documents.

### Conversation and desktop tools

- **Find a message** *(development build)*. In the conversation, choose
  **Find** or press Ctrl+F (⌘F on Mac). James ignores case and counts
  matching messages. Enter moves to the next match and Shift+Enter goes
  back. Ctrl+L (⌘L) returns to the draft. **History** also shows snippets
  around matches in saved conversations.

- **Keep a timer on your desk** *(preview.6)*. Choose **Octopus** in the toolbar
  or the compact **Pages** menu. Set the minutes and choose **Start timer**.
  The octopus watches an hourglass until the countdown ends, then holds up a
  bell. **Dismiss** returns it to rest. Click the portrait or focus **Wave hello**
  and press Space. With **Reduce motion** turned on, it holds up an arm for a
  moment. Expand **Reminders** to add a reminder. Keep James running for timers
  and reminders.

- **Find a saved conversation.** Open **History** and search saved titles and
  messages. Results show elapsed save times and are grouped into under 24 hours,
  the previous week, and older chats; missing or future times are labelled
  unknown. **Return to current conversation** leaves your draft, screenshot and
  attachments in place, even while a search filters the saved chats.

- **Ask anything.** Type in the box at the bottom and press **Send** (or
  Ctrl+Enter; ⌘ Return on a Mac). The answer appears as the model writes it.
  If the model is a "thinking" model, James says so while it thinks. Not sure
  what to ask? Click one of the example questions.
- **Stop.** **Stop (Esc)** ends an answer at once and keeps what arrived,
  marked as incomplete.
- **Copy, Ask again, Read aloud** sit beside each answer. **Ask again** sends
  your last question again and replaces the answer, keeping any new question
  you've started writing and its screenshot attachment for later.
- **Keep a copy or start fresh.** **Copy conversation**, above the chat,
  copies the messages as Markdown for you to paste into a document. It leaves
  out screenshots and your unsent draft. **New conversation** (Ctrl+N; ⌘N on
  a Mac) asks before clearing the messages, draft, screenshot, attachments
  and any unapproved action proposal. These controls stay above the messages
  while you scroll; stop a running reply before using them.
- **Work alongside James** *(development build)*. Connect a local vision
  model and [Freefall](FREEFALL.md#live-guide). In **Screen context**,
  request a Freefall preview, choose **Set up live guide…**, select an
  area and type or dictate a goal. **Start live guide** shares new views
  automatically for up to three minutes. Drag on the live picture to focus
  on a detail. Use **Update goal** to interrupt, **Pause** to suspend or
  **Stop guide** to exit. Stop capture separately in Freefall.
- **Review a Freefall task** *(development build)*. In **Screen context**,
  expand **Freefall · tasks and screen**. [Connect a local server](FREEFALL.md)
  and choose **Read Freefall tasks**. Check a task, attach it to your draft
  and ask which notes support its status. A frame is optional. Requesting
  one may start continuous capture in Freefall. Stop it separately.
- **Guide me.** Stuck on something on screen? Press **Guide me**. James hides
  for three seconds, takes one picture of your screen, and suggests up to three
  things you can try. It never clicks or types for you. This needs a model that
  can read pictures, such as Gemma 3; with other models the button is greyed
  out and says why.
- **Follow the steps.** When Guide me returns a numbered list, its checklist
  shows your current instruction and what comes next. Press **Complete current
  step** after doing it, **Pause guide** to stop progress, **Resume guide** to
  continue, or **End guide** to finish early. James records your confirmation;
  it does not check that the other app changed. The checklist also works with
  numbered screenshot marks switched off. Progress stays in memory and resets
  for a later answer, a replacement screenshot or a new conversation.
- **Keep guidance readable.** When an answer has numbered screenshot marks,
  use **Show step 1**, **Show step 2**, or **Show step 3** beside the preview
  to hide or restore individual numbers. The same choices appear on **Screen
  context**. **Show all steps** restores them. An already-open desktop overlay
  follows those choices; restoring numbers does not reopen a closed overlay.
  Hiding a number does not complete the instruction or operate the other app.
  A new screenshot or guidance answer starts with its numbers visible.
- **Ask about your screen.** On **Screen context**, press **Capture primary
  screen**, look at the preview, then tick **Attach this screenshot to my next
  question** before asking.
- **Talk.** Press **Talk** to have a spoken conversation: James listens, answers
  out loud, and listens again until you say "stop" or press Esc. On Windows this
  uses Windows speech recognition. On a Mac or Linux, open **Settings → Voice →
  Set up listening** first; it gives you the commands to copy.
- **Let James press a key or click (Windows only).** On **Computer control**, you
  can prepare one click, key press or bit of typing, or capture your screen and
  press **Suggest one action** to let the model propose one. Short requests
  such as "press enter", `type "see you at 5"` or "click at 640, 400" need no
  model at all: James reads them itself, shows **Instant:** under the message
  box, and puts them straight up for review (a screenshot is still needed so
  James knows the target window). James shows you
  exactly what will happen and in which window, and adds its own warning when
  the window is a terminal, a mail or chat app, or a checkout or sign-in page. Nothing happens until you
  choose **Allow once**; then you have five seconds to switch to that window.
  James sends nothing if a different window is in front. After each action,
  James waits for you to check the result. Try this in a throwaway window
  first: a click or Enter can submit or delete things, and James cannot undo
  input once it is sent.
- **Make it comfortable.** **Settings → Appearance and accessibility** has
  light, dark or "match my computer", high contrast, text size and reduced
  motion. Ctrl+plus and Ctrl+minus change the size too. Press **F1** for all
  keyboard shortcuts.
- **R.A.I.N. Lab.** If you run [R.A.I.N. Lab](https://github.com/topherchris420/lop-nur-twin),
  open **R.A.I.N. Lab** and press **Find the Lab** to see its research in plain
  words. Sharing it with your model is off until you turn it on.

## If something goes wrong

James explains what happened in the line of text under the message box, says
what to do, and shows the model app's own words in brackets. A red message
also has a **Troubleshooting** link back to this table.

In builds with the new setup, **James is already open** means another
window owns this profile. Switch to it or close it, then choose **Try again**.
The empty `profile.lock` file is normal even after you exit. Leave it in place.

If James cannot save your conversation or settings, a warning stays above
every page until saving succeeds. Check free disk space and that your
account can write to James's data folder, then choose **Retry saving**.
If James says **Saving is paused**, it could not preserve the original.
Copy any new work you want to keep before quitting, check the folder
and reopen James. Dismissing the warning does not re-enable saving.

If James cannot read what it saved last time (the file was damaged, or a
different version of James saved a setting this one does not know), it says
so above every page. It restores everything it can read and keeps the
original file, unchanged, in its data folder as
`session.unreadable-1.json`. To get the rest back, close James, rename that
file to `session.json` and open the version of James that saved it. The copy
holds your conversations and settings, so keep it private; **Delete all James
data…** removes it too.

| James says | What to do |
| --- | --- |
| *No answer. Start the server or check its port.* (preview.7 says *No model server answered on this computer*) | Make sure LM Studio or Ollama is open with its server started, then press **Find my model server** again. If your model app uses an unusual port, set it in **Settings**. |
| *James can't reach LM Studio on port 1234* (or Ollama, llama.cpp) | The model app isn't running, or its server is off. Start it (in LM Studio: the **Developer** tab) and press **Try again**. |
| *… is running, but it has no models yet* | Download and load a model in your model app, then try again. With Ollama, `ollama pull gemma3:4b`. |
| *… doesn't have the model “…” ready* | The model was removed or renamed in the model app. Download or load it again, or choose another model in **Settings**. |
| *“…” can't read images* | That model can't see pictures. For screen questions and **Guide me**, choose a vision model such as Gemma 3. |
| *“…” isn't a chat model* | You picked an embedding model (for example `nomic-embed-text`). Choose another model in **Settings**. |
| *This conversation no longer fits in the model's context window* | Choose **New conversation** above the chat, or load the model with a larger context length in your model app. James already leaves out old messages when it knows the model's window, and tells you when it does. |
| *… is still loading “…”* | Wait a moment and send again. |
| *… needs a sign-in or key, as cloud models do* | That is a cloud model. Choose a model that runs on this computer. |
| *… says this model runs on …, not on this computer* | Your model app sends this model's conversations to another computer. Choose a local model if you want everything to stay here. |
| *The local model server went silent for 120 seconds* / *The reply took longer than 30 minutes* | The model is too slow for this computer. Try a smaller model, or close other heavy apps. |
| **Talk** and **Dictate** are greyed out | Listening isn't set up. Hover over the button to see why, and open **Settings → Voice**. |
| *Screen capture did not return a PNG image*, or the screenshot shows only your wallpaper (Mac) | Allow James in **System Settings → Privacy & Security → Screen & System Audio Recording** (called **Screen Recording** on macOS 14 and earlier), then quit and reopen James. |
| *No screen capture tool found* (Linux) | Install a screenshot tool: `gnome-screenshot`, `spectacle`, `grim` (Wayland) or ImageMagick (X11). |
| *The window in front is not the one in your screenshot, so nothing was sent* (Windows) | Capture the screen again with the right app in front, review, and switch to it during the countdown. |
| *Check the last approved action* | James stopped while an action was pending (for example a crash). Look at the app it names, then choose **I checked the app — continue**. James never repeats it. |
| *R.A.I.N. Lab didn't answer* / *Offline… Trying again* | Start the Lab with `npm run dev`, or enter the port it prints. James keeps working without it. |
| James doesn't open on Linux | Install `libxkbcommon-x11-0` and an OpenGL driver (on Ubuntu: `sudo apt install libxkbcommon-x11-0 libgl1`). Running `james` in a terminal shows the error. |
| *James ran into an internal error in an earlier session* | James saved a short report. Please [report the problem](https://github.com/topherchris420/james/issues/new/choose) and paste the report into it; it contains no conversation text. |

## Your data and privacy

- **Check your model app's settings.** James connects to a server on this
  computer. That server can forward requests elsewhere. James warns you when
  the server reports a remote model. A missing warning cannot guarantee local
  processing. If you enable Google Cloud speech on Windows or Mac, text you
  choose to play aloud goes to Google. This can include quotes from files.
- **Your conversations and settings** are saved in one folder, so they're there
  next time: `%LOCALAPPDATA%\Vers3Dynamics\James` on Windows, `~/.james` on Mac
  and Linux. James sets owner-only permissions on Mac and Linux. On Windows it
  uses the folder's existing permissions. The files are **not encrypted**.
  Turn on BitLocker, FileVault or disk encryption to protect them if your computer is lost.
  James keeps up to 80 recent messages within a 512 KiB text budget. Messages
  over 32 KiB are shortened with a visible note. Copy a conversation before
  it reaches these limits if you want to keep every message.
- In **Settings → Privacy and your data** you can:
  - turn off **Keep my conversations on this computer** (they then disappear
    when you close James);
  - **Clear conversation…**;
  - **Delete all James data…**, which removes conversations, settings, the
    Team's tasks and notes, and crash reports, and starts setup again. A record
    of an approved action you haven't checked yet is kept until you check it.
- **Screenshots** are never saved by James. Images go to the model
  when you attach them, request visual guidance or use model-based action
  planning or review. An active Freefall live guide shares the selected area
  automatically. Switching to action planning uses a fresh full screenshot.
- **Microphone audio** is used only while you use Talk or Dictate and is deleted
  straight after it is turned into text.
- **Crash reports** are saved only on your computer and never sent anywhere.
- **Updates** are manual. **Settings → See the newest release** opens the
  releases page in your browser.

The [security notes](../SECURITY.md) go into more detail.

## Updating and uninstalling

To **update**, download the newest release and install it the same way. Your
conversations and settings are kept, and setup is not repeated.

- **Windows:** close James, run the new setup file. To uninstall, open
  **Settings → Apps → Installed apps → James → Uninstall**. The uninstaller asks
  whether to delete your conversations and settings too; the default is to
  keep them.
- **Mac:** quit James and replace it in Applications with the new one. macOS
  may ask again for Screen Recording or Microphone permission after an update.
  To uninstall, drag James from Applications to the Trash.
- **Linux:** install the new `.deb`, or run the new archive's `./install.sh`. To
  uninstall, run `sudo apt remove james`, or `./install.sh --uninstall` if you
  used the archive.

On Mac and Linux, uninstalling leaves your conversations behind in case you
come back. Use **Settings → Delete all James data…** before uninstalling, or
delete `~/.james` yourself (and the speech models in
`~/Library/Application Support/James` on a Mac, or `~/.local/share/james` on
Linux, if you set up listening).

## Getting help

- [Report a problem](https://github.com/topherchris420/james/issues/new/choose):
  no developer knowledge needed. Please don't include passwords, private
  conversations or screenshots of sensitive windows; reports are public.
- Report a security problem privately through
  [GitHub security advisories](https://github.com/topherchris420/james/security/advisories/new).
- James is a preview. The [validation ledger](VALIDATION.md) lists what has been
  tested on real computers and what hasn't yet.
