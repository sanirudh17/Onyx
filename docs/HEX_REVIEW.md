# Hex reference review

Reviewed the current development source and recently closed pull requests on
2026-11-01, including merged PRs through #780. A closed PR is not assumed merged.
GitHub member/collaborator labels do not replace code review or local checks.

## Adopted mechanisms

- Windows Vulkan acceleration for Cohere and Parakeet, with automatic device
  selection, one CPU dispatch thread on GPU and native-default CPU threading.
  The native fork is pinned to revision
  `7045d1c0fe7cee37747b2792977421d435e75fca`.
- Fresh inference sessions with cached model weights; preparation before Ready.
  Typr additionally warms multiple input shapes and expires GPU residency after
  ten idle minutes rather than retaining it indefinitely.
- Unified English GPU streaming, final buffer drain and fresh finalization tail.
  CPU uses full-recording decoding because overlapping streaming windows cost
  more CPU work. A long quiet pause falls back to the retained complete audio;
  quiet microphone samples are not deleted to accelerate recognition.
- [PR #665](https://github.com/anomalyco/hex/pull/665): a pending GPU startup
  marker selects CPU-only initialization after an interrupted native startup.
  Recovery survives normal restarts and is retried after the executable changes.
- [PR #749](https://github.com/anomalyco/hex/pull/749): preserve original invalid
  settings before repair. Typr also recovers valid fields independently and
  writes settings atomically.

The reference MIT notice is included in `src-tauri/assets/HEX_REFERENCE_LICENSE.txt`.

## Reviewed without copying unrelated code

- #770 drains queued meter data. Typr's meter is callback-driven; its new stream
  worker drains all pending audio each poll instead of accumulating one chunk
  per tick.
- #777 only reads browser addresses when website-based modes need them. Typr's
  existing context selection reads the foreground application/class rather than
  collecting browser page addresses.
- #734 concerns Linux Wayland paste after rewrite timeout. Typr's Windows path
  already uses bounded cleanup fallback, saves history before paste and keeps
  the pill processing until delivery completes.
- #771, #772 and #776 address Linux shortcut/data-root/systemd behavior; #775 is
  a macOS updater migration. #774/#780 concern Hex's dev release notes; #779 is
  localization. These do not justify adding unrelated platform machinery.

## Evidence and limits

See `UI_AND_BUG_FIXES_REVIEW.md` for CPU/GPU WAV timings and test results.
These mechanisms improve throughput and failure recovery; they do not guarantee
every word is recognized. Cold driver preparation, GPU memory use, physical
offline comparison, inaccessible browser correction fields and live long-pause
streaming remain separate validation concerns. Native driver process crashes
cannot be caught as ordinary Rust errors; startup recovery prevents a repeated
GPU initialization crash loop rather than restoring an interrupted dictation.
