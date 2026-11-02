# Onyx 0.4.1

This release updates the Onyx name and appearance, adds current local speech
models, and improves the reliability of dictation, recovery and window behavior.
Existing settings, history, dictionary, snippets and downloaded models are retained.

## Local speech models

- Add Parakeet Unified English Q8, approximately 731 MB, with native GPU streaming.
- Add Parakeet TDT v3 Q8, approximately 740 MB, for multilingual recognition across
  25 languages. This model uses complete-recording processing.
- Add Cohere Transcribe 03-2026 Q8, approximately 2.41 GB, for local multilingual
  recognition with complete-recording processing.
- Offer current Whisper Large v3 Turbo Q5, Turbo F16 and Large v3 Q5 downloads.
- Use automatic Vulkan acceleration for Parakeet and Cohere on supported Windows
  x64 hardware, with CPU fallback. Whisper retains CPU and optional NVIDIA support.
- Verify model download sizes and SHA-256 digests before installing them.
- Retire obsolete model selections while preserving existing model files.

## Preparation and responsiveness

- Prepare the selected model in the background without repeatedly preparing
  unrelated models when other settings change.
- Improve first-use warm-up and reuse prepared inference sessions when memory allows.
- Make model switching more responsive while keeping memory use bounded.
- Keep a healthy GPU session available when recognition-quality checks reject an
  empty result, instead of unnecessarily switching future recordings to CPU.
- Recover from native inference errors with a complete-recording retry path.

## Dictation quality and recovery

- Improve quiet-speech handling, stereo capture and sentence-ending preservation.
- Strengthen protection against empty or non-speech transcription results.
- Preserve recordings and transcription history before attempting text insertion.
- Improve recovery after interrupted inference or unsuccessful text insertion.
- Keep complete audio available for fallback processing rather than silently
  dropping the end of a recording.
- Improve recording-pill visibility, recovery after reload, and monitor placement.

## AI cleanup and editing

- Give dictation cleanup and Write Mode independent model selections.
- Refresh available text models from the provider, retain a cached catalog, and
  handle unavailable selections with a clear replacement choice.
- Better preserve names, URLs, email addresses, negation and intended formatting.
- Improve spoken corrections and editing without adding unnecessary cleanup calls.
- Broaden supported editable controls where Windows accessibility permits it.

## Dictionary and snippets

- Improve dictionary categories, preferred spellings, aliases and context notes.
- Use confirmed terms as recognition or cleanup guidance where supported.
- Protect snippet triggers and replacement text through the transcription pipeline.
- Improve confirmation prompts for learned corrections and keyboard interactions.
- Keep exact replacements separate from advisory vocabulary hints.

## Interface and Windows behavior

- Apply Onyx branding to the app, installer, taskbar, tray and repository.
- Refine dark and light glass themes, floating menus and panel contrast.
- Keep the main window and recording pill synchronized through theme changes.
- Restore smooth native maximize/restore movement and prevent white resize clears.
- Preserve transparency when a visible window loses focus.
- Use stable reopening behavior when restoring a minimized or hidden window.
- Prevent stale backdrop flashes when returning after the background changes.
- Start with a themed loading surface and reveal saved statistics and history
  together, without temporary zero counters or an empty-history flash.
- Make history actions more compact and improve button-label alignment.
- Bundle fonts locally and improve long model labels and custom dropdowns.

## Installation, data and privacy

- Supply Windows x64 NSIS and MSI installers with signed updater metadata.
- Preserve existing profile storage and updater trust across the name change.
- Keep speech models separate from the installer and preserve them when clearing
  generated history or recording data.
- Keep local recognition on-device. Cloud recognition sends audio to the selected
  provider; optional AI cleanup and Write Mode send text when enabled.
- Continue to respect Windows transparency preferences and supported-system limits.

Model preparation time, speed and memory use vary with hardware, recording length
and model choice. Write Mode and correction learning depend on the target app's
editable accessibility support; password fields and terminals are excluded.