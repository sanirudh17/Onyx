<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="112" alt="Onyx icon" />

# Onyx

**A fast, local-first voice-to-text dictation app for Windows.**

Press a hotkey, speak, and your words are typed straight into the window you are already in. No account, and no cloud required.

[![Latest release](https://img.shields.io/github/v/release/sanirudh17/Onyx?label=download&color=5e6ad2)](https://github.com/sanirudh17/Onyx/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-5e6ad2.svg)](LICENSE)
[![Platform: Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-0078d6.svg)](#download-and-install)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%20v2-24c8db.svg)](https://v2.tauri.app/)

</div>

---

## Overview

Onyx turns speech into text in whatever app you are using: Gmail, VS Code, Slack, WhatsApp, a terminal. A small recording pill shows that Onyx is listening, and the text is typed into the focused window when you stop.

Recognition can run entirely on your computer with Parakeet, Cohere or Whisper, accelerated by your graphics card through Vulkan when one is available and falling back to the CPU otherwise. Groq Cloud recognition is available if you prefer it. Optional AI cleanup can also run on-device, or through Gemini or Groq.

Release notes for every version are on the [Releases page](https://github.com/sanirudh17/Onyx/releases).

## Contents

- [Features](#features)
- [How it works](#how-it-works)
- [Choosing an engine](#choosing-an-engine)
- [The app, page by page](#the-app-page-by-page)
- [Download and install](#download-and-install)
- [Updating](#updating)
- [Building from source](#building-from-source)
- [Tech stack](#tech-stack)
- [Project structure](#project-structure)
- [Configuration and data](#configuration-and-data)
- [Privacy](#privacy)
- [Troubleshooting](#troubleshooting)
- [License](#license)

---

## Features

**Dictation**
- A global hotkey (default `Ctrl+Shift+Space`) that works from any app.
- Four shortcut modes: **Tap** to start and tap again to finish, **Hold** to talk and release to finish, **Double-tap** for hands-free, or **Both** (hold for a quick note, double-tap for hands-free).
- Text is typed directly into the focused window. **Paste again** (`Ctrl+Alt+V`) re-inserts the last dictation anywhere.
- **Skip long pauses** shortens silences so a long pause does not slow the result; every word is kept.
- An optional second hotkey applies a chosen AI profile to a single dictation.

**Recording pill**
- A compact dot-matrix capsule at the bottom of the screen. While you speak, a two-strand rope swells with your voice, reacting to loud and quiet moments and to pitch; when you are silent it rests as a calm line.
- While Onyx processes, the rope turns slowly. When the text is delivered, the pill closes.
- Short accidental presses with nothing said close quietly instead of reporting an error.

**Sounds and other audio**
- Optional interface sounds when dictation starts, stops or fails, with four presets (Click, Thock, Classic, Soft) and adjustable volume, or none.
- **While dictating**, Onyx can pause playing media, mute or lower other apps, or leave them alone. Only what Onyx changed is restored afterwards.

**Local speech recognition**
- **Parakeet**: Unified English with live GPU streaming, or TDT v3 for 25 languages.
- **Cohere Transcribe 2**: Cohere's newest speech model, in 2.0 (most accurate) or 2.0 Nano (smaller and faster, best for computers without a strong graphics card). It is not a streaming model, so Onyx decodes each finished phrase while you keep talking and only the last one is left when you stop.
- **Whisper Large v3 Turbo**: multilingual, in a compact Q8 or an unquantized F16 build.
- All local engines use Vulkan on supported graphics cards (NVIDIA, AMD or Intel) with automatic CPU fallback. No CUDA installation is needed.
- The selected model is loaded and warmed in the background so the first dictation is fast. The other local model is prepared when you open the Engine page, so switching engines is instant there.
- Groq Cloud recognition (`whisper-large-v3` or `whisper-large-v3-turbo`) is available as an online alternative.

**AI cleanup (optional)**
- Fixes spelling, casing, punctuation, filler words and mis-hearings that only context can resolve, while preserving names, numbers, URLs, email addresses and negations.
- Runs **on-device** with the S1-mini model (no network needed), or through **Gemini** (Google AI Studio) or **Groq**, each with a free API key.
- **Profiles**: *Cleanup* tidies what you said, *Prompt Mode* turns a spoken ramble into a structured prompt, and *Auto* matches the writing style to the app in front of you (Messaging, Email, Professional, Developer or General), with custom rules per app or website.
- Long dictations are laid out in readable paragraphs and lists. Tone, formatting presets and custom instructions apply to every pass.
- Guarded rather than trusted: a refused, empty or damaged result is discarded and Onyx falls back to deterministic cleanup, so a dictation is never lost.

**Write Mode**
- Select text in an editable field, press the Write hotkey (default `Ctrl+Shift+W`), speak an instruction, and Onyx rewrites the selection in place using Gemini or Groq.
- Follow-up edits to the same passage are understood in context. Undo with `Ctrl+Z` in the app you edited. Write Mode is not available in terminals.

**Voice commands** (spoken mid-dictation, applied offline, with or without AI cleanup)
- Casing: *"camel case get user by id"* becomes `getUserById`
- Spelling: *"spell G P U end spelling"* becomes `GPU`
- Layout: *"new line"*, *"new paragraph"*, *"new bullet"*
- Symbols: *"open paren"*, *"semicolon"*, *"hyphen"*
- Editing: *"scratch that"*, *"delete last word"*, *"all caps that"*, *"make it a list"*

**Getting your words right**
- **Dictionary**: type a name or word the way you want it spelled. Onyx passes your words to the speech model where the engine supports it (Parakeet) and to AI cleanup, and fixes what it has learned it mishears (for example "Klein" for Cline) on every engine and cleanup option, including on-device and with AI off. A made-up name that an engine spells by ear ("Sinara" or "Cinera" for Synara) is corrected too, when it sounds the same and is not an ordinary English word. File names, paths, addresses and everyday words are never changed.
- **Auto-learning**: when you correct a word Onyx typed, a small prompt offers to add it to the Dictionary. Choose Yes to add it and to remember what was misheard; No, Escape or waiting dismisses it.
- **Local cleanup**: a small on-device model (about 27 MB, from [Hex](https://github.com/anomalyco/hex)) removes filler words, stutters and self-corrections ("at 3, wait no, 4 pm" becomes "at 4 pm") and writes spoken email addresses and times properly. Apart from emails and times it only removes or re-cases words, never invents them, keeps your Dictionary words and snippet triggers, and runs in about 10 ms. On by default, English only, and it works with AI cleanup on or off.
- **Snippets**: exact find-and-replace rules, for a word that is always misheard the same way or for expanding a shortcut such as `my email`.

**History and Insights**
- **History** keeps every dictation with its raw transcript, the app it went to, the speech model, processing time and latency. Recordings are kept for seven days for playback (optional).
- Search finds whole words in any order, and "quoted phrases" exactly. Edit or delete entries, and export the history, or the current search results, as JSON or Markdown.
- **Home** shows your totals and most recent dictations; **Insights** shows time saved against typing, personal bests, the last 30 days and when in the day you dictate.

**Light in the background**
- With the window hidden in the tray, Onyx stays near idle: background checks pause, the sound output sleeps after a short silence, and on laptop battery idle GPU models also sleep after ten minutes of inactivity (staying resident while plugged in).
- Glass (acrylic) window background, light and dark themes, and start on Windows login.

---

## How it works

Everything between finishing a dictation and the text appearing runs as one pipeline. Each stage can fail without losing your words.

```
  dictation finished
        |
        v
  audio captured -----------> resampled to 16 kHz mono
        |
        v
  speech check -------------> a brief press with no speech closes quietly
        |
        v
  transcription ------------> Parakeet / Cohere / Whisper (Vulkan or CPU) or Groq Cloud
        |                     a failed recording is kept so you can retry it from Home
        v
  dictionary + snippets ----> preferred spellings and exact replacements
        |
        v
  local cleanup ------------> filler words, stutters and self-corrections removed on-device
        |
        v
  email assembly -----------> "name at gmail dot com" becomes name@gmail.com
        |
        v
  AI cleanup (optional) ----> on-device, Gemini or Groq; style from profile and app
        |                     guarded: refusals, dropped details and empty output fall back
        v
  voice commands -----------> casing, layout, symbols, editing
        |
        v
  typed into the focused window, and saved to History
```

**Why the order matters.** Email assembly runs before the AI pass, because the AI can only protect an address it can recognise as one. Voice commands run last, so nothing afterwards can undo them, and they behave the same with AI cleanup on or off.

---

## Choosing an engine

| | Parakeet | Cohere | Whisper | Groq Cloud |
|---|---|---|---|---|
| Runs on | Graphics card (Vulkan) or CPU | Graphics card (Vulkan) or CPU | Graphics card (Vulkan) or CPU | Groq servers |
| Network needed | No | No | No | Yes |
| Audio leaves your computer | No | No | No | Yes |
| Download | About 731 MB or 740 MB | About 2.35 GB (2.0) or 528 MB (Nano) | About 886 MB or 1.6 GB | None |
| Languages | English (Unified), or 25 languages (TDT v3) | English | Multilingual | Multilingual |
| Live streaming | Unified English | No (phrases decode while you talk) | No | No |

**Parakeet Unified English** is the recommended starting point on most computers: it is fast, accurate, and transcribes while you speak. Choose **TDT v3** for other languages, **Cohere Transcribe 2.0** for the most accurate local recognition if you have the memory (or **2.0 Nano** for a lighter, faster version), or **Whisper** if you already prefer it.

Models download separately from the installer. Onyx checks each download's size and SHA-256 before using it. Speed and accuracy depend on your hardware, microphone and audio.

**AI cleanup providers**

| | On-device (S1-mini) | Gemini | Groq |
|---|---|---|---|
| Network needed | No | Yes | Yes |
| Text leaves your computer | No | Yes, to Google | Yes, to Groq |
| Setup | Download the model (about 380 to 460 MB) | Free Google AI Studio key | Free Groq key |

---

## The app, page by page

**Home**: your totals (dictations, words, average pace) and recent dictations, with copy, playback and delete.

**History**: every dictation with search, a reading pane with the raw transcript and details, editing, playback of kept recordings, and export.

**Insights**: time given back compared with typing, personal bests, the last 30 days, and when you dictate.

**AI**: the cleanup switch, provider and model, profile and style, output presets, tone, formatting, custom instructions and app context rules.

**Engine**: the speech engine, its model and download, and the Groq key for cloud recognition.

**Recording**: shortcut mode, skip long pauses, the main and optional AI hotkeys, paste again, and Write Mode.

**Dictionary** and **Snippets**: your preferred spellings and exact replacements.

**Settings**:
- *General*: microphone, what happens to other audio while dictating, sounds, start-up behaviour, updates, how long recordings are kept, and clearing local data.
- *Commands*: every spoken command, with examples.
- *Appearance*: theme and the acrylic window background.

---

## Download and install

**Requirements**
- Windows 10 or 11, 64-bit
- About 1 to 3 GB of free disk space for a local model (none if you use Groq Cloud)
- A graphics card is optional; Onyx falls back to the CPU

### 1. Install

1. Open the [latest release](https://github.com/sanirudh17/Onyx/releases/latest).
2. Under **Assets**, download the `Onyx_<version>_x64-setup.exe` installer (the `.msi` is an alternative for managed computers).
3. Run it. Windows SmartScreen may warn that the installer is not code-signed; choose **More info**, then **Run anyway**.
4. Launch **Onyx**.

Onyx keeps running in the system tray when you close the window, so the hotkey keeps working. Quit from the tray icon.

### 2. Choose an engine and download its model

Open **Engine**, choose an engine and model, and click **Download**. Wait for the download to be verified and the model to finish preparing. The [table above](#choosing-an-engine) helps you choose.

### 3. Optional: turn on AI cleanup

Open **AI**, switch **AI Cleanup** on, and choose a provider:
- **On-device**: download the S1-mini model. Nothing leaves your computer.
- **Gemini**: create a free key at [Google AI Studio](https://aistudio.google.com/apikey) and paste it in.
- **Groq**: create a free key at [console.groq.com](https://console.groq.com) (Groq with a **q**, not grok.com). Groq keys start with `gsk_`.

Keys are saved when you click outside the box. The same Groq key is used for Groq Cloud recognition.

### 4. Dictate

1. Click into any text field.
2. Press `Ctrl+Shift+Space` and speak.
3. Press it again to finish. Your words are typed into that field.

To hold the keys while speaking instead, open **Recording** and choose **Hold** (or another shortcut mode). The hotkey can be changed on the same page.

---

## Updating

Onyx checks GitHub for a newer release when it starts. If one exists, a message in the title bar offers **Update** or **Later**. Updating downloads a signed installer, closes Onyx, installs, and reopens it. Settings, history, the dictionary, snippets and downloaded models are kept.

Nothing is downloaded or installed until you click **Update**. **Later** hides that particular version; a newer release shows the message again. You can check at any time from **Settings, General, Updates**.

---

## Building from source

**Prerequisites**
- [Node.js](https://nodejs.org), current LTS
- [Rust](https://rustup.rs), current stable toolchain
- Visual Studio Build Tools with the C++ workload, CMake, and the [Tauri v2 prerequisites](https://tauri.app/start/prerequisites/)
- The [Vulkan SDK](https://vulkan.lunarg.com/), with `VULKAN_SDK` set to its installation directory

### Native runtimes

Stage the pinned Vulkan loader (the SDK and graphics drivers are never bundled) and the CPU Whisper sidecars:

```powershell
powershell -NoProfile -File scripts/prepare-vulkan-runtime.ps1
powershell -NoProfile -File scripts/prepare-whisper-runtime.ps1
```

Both scripts verify their pinned downloads. Local inference is built with AVX2, FMA and F16C; older CPUs are not supported.

### Run and build

```bash
git clone https://github.com/sanirudh17/Onyx.git
cd Onyx
npm install

npm run tauri dev     # development
npm run tauri build   # installers
```

Installers are written to `src-tauri/target/release/bundle/nsis/` and `src-tauri/target/release/bundle/msi/`. Speech models are downloaded from inside the app.

### Publishing a release

The updater only accepts installers signed with the private key matching `plugins.updater.pubkey` in `tauri.conf.json`. Keep the key and its password outside Git.

```powershell
npm run tauri -- build --ci --no-sign --bundles nsis,msi
powershell -NoProfile -File scripts/sign-local-release.ps1 -Version <version>
powershell -NoProfile -File scripts/write-latest-json.ps1 -Version <version> -NotesFile release-notes-v<version>.md
node scripts/verify-release.mjs <version> --candidate
```

The signing script reads the key from the local credential store and refuses a signature that does not verify against the public key. Upload the installer, the MSI, the `.sig` file, the BOM-free `latest.json` and `SHA256SUMS.txt` to the GitHub release; the updater reads `latest.json` from the latest release. Updater signing is separate from Windows Authenticode signing, so SmartScreen may still warn.

### Tests

```bash
cd src-tauri && cargo test --lib   # Rust unit tests
npx tsc --noEmit                   # frontend type check
npx vite build                     # frontend production build
```

---

## Tech stack

| Layer | Technology |
|---|---|
| Shell | [Tauri v2](https://tauri.app) |
| Backend | Rust |
| Frontend | TypeScript, CSS, [Vite](https://vitejs.dev), [Hugeicons](https://hugeicons.com) |
| Audio | [`cpal`](https://github.com/RustAudio/cpal) capture and playback; Silero speech detection through [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) |
| Local recognition | GGUF inference through [transcribe.cpp](https://github.com/anomalyco/transcribe.cpp), Vulkan with CPU fallback |
| On-device AI cleanup | [llama.cpp](https://github.com/ggml-org/llama.cpp) server with the S1-mini model, Vulkan or CPU |
| Local cleanup | Hex's CleanupTaggerV3.1 ONNX tagger through [tract](https://github.com/sonos/tract) (pure Rust, CPU) |
| Cloud services | Groq (recognition and text), Google Gemini (text) |
| System integration | Win32 APIs for hotkeys, focus detection, accessibility, media control and text insertion |

---

## Project structure

```
Onyx/
├── index.html                  # main window markup
├── src/
│   ├── main.ts                 # settings, history and page wiring
│   ├── refresh.ts              # Home, History detail, Insights, icons, controls
│   ├── pickers.ts              # shortcut-mode and sound pickers
│   ├── overlay.html            # the recording pill
│   ├── learning.ts             # the dictionary suggestion prompt
│   └── style.css, refresh.css  # styles
└── src-tauri/src/
    ├── recorder.rs             # the record-to-text pipeline
    ├── audio.rs                # capture, resampling, level metering
    ├── speech_detection.rs     # speech / no-speech check
    ├── gguf_asr.rs, gguf_stream.rs  # local model loading, warm-up and streaming
    ├── transcribe_*.rs, whisper_gguf.rs  # engines
    ├── ai_postprocess.rs       # profiles, prompts, guards and fallback
    ├── local_llm.rs, gemini.rs # on-device and Gemini cleanup
    ├── write_mode.rs           # rewriting selected text
    ├── dictionary.rs, learning.rs, vocabulary.rs  # dictionary and auto-learning
    ├── ../crates/onyx-cleanup/  # Hex's local cleanup tagger (its own crate)
    ├── sounds.rs, media_control.rs  # interface sounds and other apps' audio
    ├── overlay.rs              # pill window lifecycle
    ├── history.rs, history_audio.rs # history and kept recordings
    └── main.rs                 # app setup, commands, tray and hotkeys
```

---

## Configuration and data

Settings, history, the dictionary and downloaded models are stored in `%APPDATA%\com.typr.app\` (an earlier identifier, kept so existing installations keep their data):

```
%APPDATA%\com.typr.app\
├── config.json        # settings, including API keys
├── dictionary.json    # dictionary entries and snippets
├── history.json       # dictation history
├── history-audio\     # recordings kept for playback (deleted after seven days)
├── recovery-audio\    # recordings that failed, kept so you can retry them
└── <model folders>    # downloaded speech and AI models
```

API keys are stored in plain text in `config.json` and are only sent to their own provider. **Settings, General, Clear local data** removes history, recordings and logs.

---

## Privacy

Where your audio and text go depends on your choices:

- **Fully offline**: a local engine with AI cleanup off, or with on-device cleanup. Nothing leaves your computer.
- **Groq Cloud recognition** uploads your recorded audio to Groq.
- **Gemini or Groq AI cleanup** and **Write Mode** send the transcript (or the selected text and your instruction) to that provider, along with relevant dictionary spellings.

History, recordings, the dictionary, snippets and settings stay on your computer. Onyx has no analytics, no telemetry and no account. Auto context detection reads which app is focused to choose a writing style; window titles are not recorded.

---

## Troubleshooting

**Nothing happens when I press the hotkey.** Another app may already use that combination. Onyx keeps your previous hotkey and reports the conflict on the Recording page; choose a different combination there.

**Dictation does nothing, or says the model is missing.** Each engine needs its own model. Open Engine, select the engine you want, and download its model.

**The first dictation is slow.** The selected model is prepared in the background after Onyx starts or after you switch engines. Wait for preparation to finish on the Engine page.

**"Nothing heard."** Check the microphone selected under Settings, General, and that Windows allows apps to use it. Very short presses with nothing said close quietly and are not reported.

**A recognition failure says the recording was saved.** Open Home and retry it with the current engine.

**AI cleanup seems to do nothing.** Check that AI Cleanup is on and that the chosen provider has a key (or that the on-device model is downloaded). If a result is rejected by the guards, Onyx uses deterministic cleanup instead; the log records why.

**My Groq key is rejected.** Use a key from console.groq.com (Groq with a q, not grok.com). Groq keys start with `gsk_`. OpenAI keys do not work.

**Auto mode picks the wrong style.** Add an app context rule on the AI page. Leave the app blank and set only a title filter to match a website in any browser.

**A name is always transcribed wrong.** Add the preferred spelling to the Dictionary. Onyx fixes made-up names that are spelled by ear and remembers words you correct after dictating; AI cleanup helps with the rest. For an unconditional replacement, add a Snippet.

---

## License

[MIT](LICENSE), (c) 2026 Sanirudh (sanirudh17)

Built on [transcribe.cpp](https://github.com/anomalyco/transcribe.cpp), [Tauri](https://tauri.app), [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [llama.cpp](https://github.com/ggml-org/llama.cpp), [OpenAI Whisper](https://github.com/openai/whisper), [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache-2.0), and NVIDIA's [Parakeet](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) models (CC-BY-4.0). Some interaction ideas are adapted from [Hex](https://github.com/kitlangton/Hex) (MIT), and the local cleanup tagger and its runtime come from [Hex](https://github.com/anomalyco/hex) (MIT). Model licenses are listed in [Current local speech models](docs/CURRENT_LOCAL_MODELS.md).
