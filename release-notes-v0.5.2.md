# Onyx 0.5.2

This update fixes the tray-open white flash and reveal delay on Windows 11,
tightens collapsed sidebar alignment and rapid tab-switching responsiveness,
prevents Local Whisper from being evicted on unrelated setting changes, adds
battery-only idle GPU sleep for laptops, and trims background CPU, memory, and
startup overhead across the app. Existing settings, history, dictionary,
snippets and downloaded models are kept.

## Window, tray and navigation

- Opening Onyx from the system tray no longer flashes white, loses focus behind
  the Windows 11 tray overflow popup, or pauses for 1 to 2 seconds. The window
  is cloaked in DWM across restore, centering and two vsync frames, then
  uncloaked and focused immediately on the UI thread.
- Restoring a window that was maximized and then minimized now unmaximizes
  cleanly before centering, and the WM_SIZE backdrop guard checks the minimized
  state rather than maximized.
- Collapsed sidebar alignment at fractional display scales (such as 125% DPI)
  has been fixed: the active nav indicator uses a compact rounded square, the
  Settings and Insights icons sit centered inside it, the mini status indicator
  lines up cleanly with every sidebar icon, and the nav highlight no longer
  glitches during sidebar collapse or expand.
- Switching tabs rapidly is now instant and smooth: segmented control snapping
  batches DOM reads before writes, scopes work to the active page, and avoids
  invalidating root CSS variables on every click; Insights renders lazily and
  caches until history or the date changes (including after edit, delete or
  undo); rapid switches skip the page fade-in delay.

## Local speech, AI and battery

- Fixed a bug where saving any unrelated setting (such as theme, hotkey, volume
  or AI tone) evicted the loaded Local Whisper GGUF model from memory and forced
  a cold reload on the next dictation.
- Startup Parakeet prewarming now routes through the unified Parakeet loader so
  both GGUF and legacy ONNX variants warm reliably.
- Silero speech detection (VAD) now warms on a background thread shortly after
  startup instead of initializing lazily on the first dictation stop.
- Added battery-only idle GPU sleep for laptops: while plugged in on AC power,
  the selected GGUF speech model and on-device AI server stay warm indefinitely
  for instant dictation; on DC battery, idle GPU models and the local AI server
  sleep after ten minutes of inactivity so discrete GPUs can power down, and
  re-warm automatically on the next dictation.
- Removed the obsolete "Whisper processing: CPU / NVIDIA GPU (685 MB download)"
  row from the Engine page and its startup CUDA checks, since Local Whisper runs
  automatically on Vulkan GPU or CPU with no CUDA download required.

## Performance and memory

- Real-time audio capture no longer holds the sample buffer lock across the
  4096-point FFT or allocates inside the audio callback; the Hann window, band
  bin ranges and scratch buffers are precomputed once per stream, and stereo
  capture is downmixed before pitch estimation.
- Eliminated O(N x M) per-cell string allocations in AI name-repair alignment
  and added a bounded compiled-regex cache for Dictionary snippets and learned
  spellings.
- History audio availability checks now use a single directory scan instead of
  per-entry file stat calls.
- Fixed an unbounded Blob URL leak in History audio playback (now LRU-capped
  with object URL revocation and concurrent-load deduplication), removed unused
  JavaScript WAV peak parsing, stopped recreating play-button SVGs on every
  timeupdate tick, batched waveform bars into two canvas passes, and
  disconnected detached ResizeObservers.
- Faster cold startup: non-Home fetches (microphones, dictionary, model checks
  and app rules) run in parallel without blocking initial Home paint, while
  guarding saved microphone selection until device enumeration finishes.
- Reduced idle main-window polling when away from the Engine and AI tabs,
  removed ~197 KB of unused bundled IBM Plex Sans font files, debounced History
  search input, made the custom-select scroll handler passive and O(1), and
  batched overlay dim-dot rendering.
- Enabled release binary optimizations (ThinLTO, single codegen unit and symbol
  stripping).

## Notes

- The installer is not Authenticode-signed, so Windows SmartScreen may show a
  warning. Choose More info, then Run anyway. Updates from inside Onyx are
  signed and verified.
