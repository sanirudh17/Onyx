# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

Desktop app for Windows built with Tauri 2: a web frontend (vanilla TypeScript and
CSS, Vite) inside a native window. Minimum window 700 by 500 logical pixels; no
mobile layout.

## Users

Primarily the owner and similar power users: developers and heavy writers who
dictate many times a day into coding agents, browsers, chat apps and editors on a
Windows laptop. The broad public is a second audience, so the app must stay
approachable for people who are not technical.

## Product Purpose

Onyx turns speech into finished text in whatever application has focus. The user
presses a hotkey, speaks, and the cleaned transcript is pasted where they were
typing. Success means dictation is fast enough to replace typing, accurate on the
user's own names and terms, and never loses what was said.

## Positioning

- **Local-first speed:** recognition (Parakeet, Cohere, Whisper) and cleanup
  (Superwhisper S1-mini) run on the user's own GPU, offline, typically in under two
  seconds per dictation.
- **Free to run:** no subscription. Local models, plus optional free-tier cloud
  services (Google AI Studio Gemini, Groq) with the user's own keys.
- **Accuracy you control:** a personal dictionary, learning from the user's
  corrections with confirmation, Write Mode, Prompt Mode and per-app styles.
- **Windows-native polish:** designed for Windows (acrylic material, centered
  window, tray, global shortcuts), not a port of a Mac app.

## Operating Context

The main window is visited briefly to change settings, review History, or manage
the Dictionary; most use happens through hotkeys and a small recording pill over
other apps. Text is pasted into third-party apps (Edge, Chrome, Electron apps,
terminals, editors). Users compare Onyx with Wispr Flow, Superwhisper, Hex and
FluidVoice.

## Capabilities and Constraints

- Engines: Parakeet (Unified English, TDT v3) and Cohere on the GPU through
  transcribe.cpp/Vulkan with CPU fallback; Whisper on CPU with optional NVIDIA;
  Groq cloud recognition.
- Cleanup providers: on-device S1-mini, Gemini, Groq. Editing strength Clean or
  Light. Write Mode rewrites a verified selection; Prompt Mode turns speech into a
  prompt.
- Dictionary suggestions always require the user's confirmation. Windows
  accessibility cannot expose every third-party text field, so learning is not
  universal.
- Media can be paused, muted or lowered while dictating; long pauses can be
  skipped; Ctrl+Alt+V pastes the last result again.
- Recording audio is kept for seven days so History can replay it (planned in the
  UI refresh).
- Accuracy and speed depend on recordings and hardware. Never promise perfect
  recognition, universal learning, or measured performance for untested engines.
- This worktree is for development review. Release builds, merging and publishing
  require the user's approval.

## Brand Commitments

- The name Onyx, its mark (`src/sidebar-icon.png`, `src-tauri/icons/icon-source.png`)
  and its indigo accent stay.
- Font, icons and layout are free to change. The UI refresh adopts Geist, the
  Hugeicons free set, and dedicated Home, History, Insights and Settings pages.
- Native translucent glass (Windows acrylic) remains part of the identity, with a
  setting to turn it off.
- Reference apps for craft level: Zeron first, Synara second, plus the owner's own
  Glint, Seek and Carbon apps. Onyx must stay recognizably its own, not a copy of
  any of them.

## Evidence on Hand

- Measured on the owner's RTX 4050 laptop: Parakeet Unified about 0.1 to 0.4
  seconds per dictation, Cohere about 0.3 to 0.6 seconds after warm-up, S1-mini
  cleanup about 0.2 to 0.8 seconds, Gemini 3.5 Flash-Lite about 1 second.
- Real history of the owner's dictations exists locally; it is private and never
  goes into designs or screenshots.
- No testimonials, customers, press or pricing exist; never invent them.

## Product Principles

1. Never lose what the user said: failures keep the audio and offer Retry.
2. Speed is a feature: nothing in the UI may add latency to dictation.
3. The user stays in control: suggestions ask, never apply silently.
4. Local and free by default; cloud is an explicit choice.
5. Settings are for setting things; the app's own pages are for using it.

## Accessibility & Inclusion

Visible keyboard focus on every control, custom dropdown panels instead of native
selects, reduced motion respected, and opaque fallbacks when transparency is
reduced or acrylic is off.
