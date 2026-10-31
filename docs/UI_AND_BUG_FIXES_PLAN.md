# UI and bug fixes

Base: v0.3.2 / 9625f77. Work is isolated in `UI-and-bug-fixes`.
The user authorized development changes and a dev-server preview, not a release
build, merge, version bump or publication.

## Confirmed findings

- Parakeet logs show `empty text for audible audio; refusing partial
  transcription`. The recorder deletes the audio and returns before History.
- History is currently saved only after paste succeeds, so an injection failure
  also loses access to a completed transcript.
- The pill is hidden before a blocking accessibility lookup and clipboard
  injection; that lookup can account for a gap between completion and paste.
- TDT v3 background decoding is an environment-only opt-in, not the default.
  It is an offline model with buffered decoding, not Parakeet Unified English.
- Clear Data removes selected generated files and History but not broader app
  cache roots, incomplete downloads or WebView cache. It cannot reclaim compiler
  targets or other apps' storage, and must never erase models/preferences by
  accident.
- Hex is MIT licensed. Its current catalog uses transcribe.cpp GGUF models,
  including Cohere Transcribe, Parakeet Unified English and TDT v3. These are
  materially different from Typr's current int8 ONNX decoder path.

## File-by-file implementation

1. `transcribe_parakeet.rs`, `recorder.rs`, `history.rs`: recover empty-chunk
   failures, preserve completed text before paste, retain bounded recovery audio
   on recognition failure, and overlap model preparation with capture.
2. `paste.rs`, `selection.rs`, `learning.rs`: fast checked Windows paste; remove
   accessibility waits from paste completion; expand safe observation while
   retaining field identity, password protection and explicit confirmation.
3. `overlay.rs`, `src/overlay.html`: fix watchdog lifecycle races, replay active
   state into replacement documents, and keep renderer timers responsive.
4. New local-model manifest/backend plus `main.rs`, `settings.rs`, `model_cache.rs`,
   `src/main.ts`, `index.html`: verified on-demand Cohere and current Parakeet
   models, correct streaming capability labels, current Whisper choices/runtime;
   remove Nemotron engine UI/backend and migrate its old setting to a local
   alternative. Remove only the explicitly requested Nemotron model directories
   from this machine after validating their paths.
5. `ai_postprocess.rs`, `dictionary.rs`, `vocabulary.rs`: inspect fidelity and
   formatting failures, ground learned names and shortcut triggers contextually,
   preserve literal snippet expansions. No phrase-specific patches or blind
   dictionary replacements.
6. `data_cleanup.rs` and General settings: measure reclaimable app-owned caches,
   report actual bytes freed, reject links/outside paths, retain personal
   settings and downloaded models unless separately removed by the user.
7. `main.rs`, `src/style.css`, supporting surfaces: real Windows acrylic with
   transparent WebView composition, light/dark glass tokens and matching menus,
   inputs, buttons, sidebar and dialogs. Preserve Typr's current navigation,
   typography, native custom dropdowns and centered launch behavior. Inspect
   Glint and Seek's compositor and theme behavior as local references.
8. Focused Rust/TypeScript checks and disposable dev fixtures; verify visual
   changes in both themes and native desktop transparency. Start the dev app
   for user review. Do not make installers or publish this worktree.

## Engine evidence

The supplied Hex screenshot confirms Cohere Transcribe (2.4 GB) as its active
model. Benchmark figures shown by Hex are not Typr measurements. Current
Parakeet Unified English is a separate RNNT model supporting streaming; older
TDT v3 is an offline model. Cohere/Fluid model licenses and native-runtime
compatibility must be verified before offering downloads.

Windows accessibility cannot expose protected or unsupported text fields
universally. Extend coverage and provide an explicit fallback; do not claim
universal observation or perfect acoustic accuracy.
