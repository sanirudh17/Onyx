# Onyx 0.4.1

Onyx is the new name for Typr. Existing settings, history, dictionary, snippets,
downloaded models and updater trust remain in the same local profile.

## Identity and interface

- Keep recording-pill themes synchronized through rapid light/dark changes;
  ignore obsolete startup settings and native OS notifications for explicit themes.
- Use Glint-style system acrylic with stable reopening and smooth native
  maximize/restore transitions. Keep visible inactive windows translucent.
- Start on a themed loading surface and reveal saved statistics and history
  together, without a white frame or temporary zero counters.
- Apply the supplied monochrome waveform icon to the app window, taskbar, tray,
  installer, sidebar and README. Rename visible titles and tray actions to Onyx.
- Add a neutral dark acrylic canvas and matching light theme. Unify the sidebar
  and content tint, soften panels and preserve subtle control boundaries.
- Give floating selectors, confirmation dialogs and in-app warning/undo prompts
  a shared translucent material. Respect reduced transparency and forced colors.
- Center button and toggle labels with restrained glass highlights and stationary
  text. Improve snippet spacing, dictionary density and keyboard actions.
- Widen model labels enough to read, wrap long choices and remove the redundant
  dropdown for the single Cohere model. Explain Whisper quantization differences.
- Use bundled fonts so offline startup does not wait for a font service.

## Local speech engines and responsiveness

- Add pinned, verified Cohere Transcribe 03-2026 Q8 and current Parakeet GGUF
  Unified English and multilingual TDT v3 choices. Retire Nemotron from the UI.
- Use Vulkan acceleration for Cohere and Parakeet when available, with CPU
  fallback, one GPU dispatch thread and complete-recording retry on native GPU
  errors. Recognition-quality checks no longer permanently evict a healthy GPU.
- Prepare the selected model in a coalescing background queue. Skip missing
  models before native driver initialization and scope preparation status to
  the selected installed model. Cancel obsolete Whisper startup work.
- Keep one previously prepared model briefly when measured GPU memory permits.
  Reuse it on return, reap standby after three minutes, and retain active GPU
  weights for at most ten idle minutes. Low-memory devices avoid this standby.
- Release and remove model files on background workers with visible progress;
  preserve unrelated loaded models when removing a different GGUF model.
- Support native GPU streaming for Parakeet Unified English with complete tail
  draining and full-recording fallback. TDT v3 uses batch recognition.
- Bundle the small Vulkan loader and CPU Whisper runtime, keeping the optional
  CUDA package separate and removable. Do not package speech-model weights.

## Capture, cleanup and delivery

- Improve shared quiet-speech capture and silence handling for cloud and local
  engines; retain final words and reject confidently silent audio.
- Preserve meaningful transcript content through bounded cleanup validation,
  spelling repair, dictionary reassertion and protected snippet expansion.
- Remove safe grammatical restarts and explicit adjacent phrase corrections
  without an additional AI request. Keep literal/raw-mode safeguards, names,
  numbers, negations, URLs, emails, paths and complete clauses protected.
- Keep intelligent paragraphs and bullets in cleanup and every Auto profile.
  Allow separate AI model choices for cleanup and Write Mode.
- Save transcription before paste and keep the processing pill active through
  delivery. Use one checked keyboard-input batch for normal Windows paste.
- Recover a stalled or hidden pill from its rendered-frame heartbeat without
  stopping the recording. Preserve shared WebView environment options.
- Retain failed prepared audio in a bounded local recovery area for manual retry.

## Windows integration and maintenance

- Use the Glint-style DWM acrylic and full-client material in development and
  packaged builds. Preserve non-client material appearance without changing
  keyboard focus. Seed the transparent WebView background early, suppress
  background erase and avoid resetting the WebView during native resize
  animations. Preserve centered tray restore.
- Expand editable-field detection with focused-child and legacy accessibility
  support while protecting passwords, read-only fields and terminals.
- Improve correction observation and Write Mode selection safety. Support still
  depends on the target application's accessibility and clipboard behavior.
- Clear owned generated caches with a reclaimed-byte report while preserving
  settings and models; report locked files instead of claiming full removal.
- Recover partial settings safely and back up the original before repair.
- Update vulnerable frontend build dependencies within the supported range.

## Scope and review notes

Selected mechanisms from Hex were reviewed and adapted with license attribution;
this release does not copy every upstream feature. Native startup work and driver
shader compilation can still make a cold model slower than a resident one.
Speech recognition remains fallible, especially for quiet audio and unfamiliar
names. Windows controls native animation timing and system notification styling.

This package is supplied locally for review. It has not been published to GitHub.
