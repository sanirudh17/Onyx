Historical development checkpoint. Final behavior and validation are recorded in
DESIGN.md and RELEASE_0.4.1_VALIDATION.md.

# UI and bug fixes: development review

Worktree: `UI-and-bug-fixes`. No release installer, merge, version bump or
publication has been performed. This is a development review, not a release
approval or a promise of error-free recognition.

| Original issue | Implemented | Verification and limits |
| --- | --- | --- |
| Lost local dictations | Save History before paste; atomic History writes; bounded retained audio and save-only Retry after recognition failure | Unit coverage passes. Retry does not paste into a stale target. Some recognition failures remain possible. |
| Local model alternatives | Current Parakeet Unified English and TDT v3 GGUF, current Whisper families, Cohere Transcribe with automatic acceleration | Quiet retained audio decoded correctly on both Parakeet choices and Cohere. Whisper Turbo CPU replay was much slower. |
| Nemotron and legacy confusion | Nemotron removed from active code/UI; retired model choices/download routes removed; settings migrate | Old downloaded weights remain on disk because automatic approval review rejected deletion. |
| Dictionary names and local snippet triggers | Supported Parakeet decoder receives bounded confirmed spellings and snippet trigger hints | Controlled synthetic replay corrected Tori to Tauri with hints; aliases and snippet payloads never enter the hint list. Longer real speech still has errors. No hardcoded user-word replacements. |
| Missing recording pill | Same process-wide WebView2 flags, event capability, early readiness listener, direct readiness signal and bounded watchdog repair | Native readiness handshake received; main and overlay WebViews present; user confirmed the pill appears. |
| Paste after pill finishes | Keep processing visible through delivery; remove unnecessary Windows waits and pre-paste accessibility wait | Recent live paste-and-history measurements were 22–32 ms. Receiving apps can still delay rendering. |
| Clear Data not reclaiming caches | Delete exact app-owned caches/recovery recordings, reject linked paths, report actual deleted bytes and locked files | Disposable fixture verifies reclaimed bytes while settings/models survive. Real user data was not cleared for testing. |
| Offline-local latency | Skip background cloud catalog work when local + AI off, ship fonts locally; retain proxy bypass for loopback inference | Native inference works with unreachable proxy settings. Physical network-off/on comparison remains unverified. |
| Auto-dictionary correction popup | Existing anchored accessibility observer supports editable text/value controls and retries brief provider interruptions; observation preparation no longer blocks paste | Not universal. Real terminal surfaces and apps that expose no editable accessibility text remain unsupported. Browser/app-by-app correction tests are still required. |
| Glass and controls | Shared neutral black native acrylic canvas, subtle sidebar/borders, opaque accessibility fallbacks, custom dropdowns | Current native dark/light captures reviewed; original Typr sidebar, font and accent retained. |
| Snippets appearance | More separation between creation and active list, translucent rows, quiet sentence-case headers, neutral payload text, keyboard-visible actions | Native dark/light captures and real WebView DOM measurements. |

## Checks completed

- Rust library: 500 passed, zero failed, six ignored.
- Full native dev app compiled and started, with overlay readiness confirmed.
- TypeScript type check and Vite asset compilation passed.
- Native WebView probe found no horizontal overflow or broken images at 1160×720.
- Controlled decoder hints: approximately 646 ms for TDT v3 and 695 ms for
  Unified English on the synthetic test phrase, excluding model load.
- Retained quiet sentence: TDT v3 with vocabulary 461 ms; Cohere 3,770 ms,
  excluding model load. These are individual checks, not a benchmark distribution.

The latest user captures used Parakeet with cloud AI cleanup enabled:

| Recording duration | Audio preparation | Recognition | AI cleanup | Total after release | Paste/history |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 23.91 s | 584 ms | 3,622 ms | 1,531 ms | 6,729 ms | 22 ms |
| 71.38 s | 836 ms | 8,631 ms | 2,411 ms | 12,657 ms | 29 ms |

These captures do not establish offline performance with AI disabled. The
current CPU Parakeet adapter processes complete recordings in bounded chunks;
it does not claim live CPU streaming. Native model loading is cached.

## Remaining validation before a release

1. Repeat the same retained quiet/normal clips with the network physically
   disconnected and AI off. Do not compare different spoken recordings.
2. Exercise failed recognition, save-only Retry and failed paste in the actual
   target applications, confirming History retains the result.
3. Correct a freshly dictated name in Notepad and browser textareas and
   contenteditables; confirm a single consent popup and correct spelling. Record
   unsupported providers explicitly rather than promising universal coverage.
4. Test dictionary/snippet phrases in ordinary context and near-matching words;
   hints must not force an unrelated preferred spelling.
5. Obtain user approval before release packaging or merging.

## Small-model assessment (research only; omitted from integration)

Assuming “Photon 2.5” means **Phonon-2.5 English**, its publisher reports a
157.6 MB download, Windows CPU support and 4.82% average WER across seven public
English test sets. Fluid Speech Mini publishes a 302 MB Windows ONNX build and
a 347 MB GGUF build, with English dictation and competing-speaker training.
Their published scores use different evaluation groupings and are not a direct
Typr comparison. Neither model has been integrated or benchmarked here.

Fluid Mini is a promising dictation-focused candidate; Phonon is attractive for
disk footprint. Compare both on the same retained soft-speech, silence,
dictionary-name and long-form fixtures before changing defaults. Both are ASR
engines, not transcript post-processing models.

Sources: [Phonon model card](https://huggingface.co/FermionResearch/Phonon-2.5-English),
[Fluid Speech Mini model card](https://huggingface.co/FluidVoice-Labs/fluid-speech-mini-onnx).

## Vulkan acceleration update

Following the user's explicit request, Windows x64 now builds the same Vulkan
backend used by Hex and chooses the device automatically. CPU fallback remains.
GPU sessions dispatch on one CPU thread, while CPU sessions use the native
runtime's bounded default. Initial GPU preparation decodes 1.5, 8 and 25 seconds
of synthetic silence and probes streaming-capable models. That output is
discarded. A failed GPU decode
retries the entire original recording on CPU, preserving recovery behavior.

Only the current catalog's F32/F16/Q8 shaders are embedded. The official pinned
Vulkan loader and license are installed beside the executable, so missing GPU
drivers do not become a missing-loader startup failure. The loader is 1,729,464
bytes. The development SDK and CUDA libraries are not bundled for these engines.
The final installer-size change is not measured because no installer was built.

Fluid Mini is omitted as requested. Its published GGUF uses a different metadata
and tensor convention and failed the direct runtime compatibility check. No
unsupported entry was added to the selector.

### Measured accelerated recognition (RTX 4050)

| Prepared recording | CPU comparison | Warm Vulkan recognition |
| --- | ---: | ---: |
| Cohere quiet sentence, 3.69 s including tail | 0.94?1.78 s with runtime-default CPU threads | 257 ms |
| Cohere longer paragraph, 24.36 s including tail | 6.40?7.53 s | 1,046 ms |
| Parakeet TDT v3 same paragraph, dictionary hints enabled | 3,014 ms | 730 ms |
| Parakeet Unified quiet sentence, hints enabled | 461 ms in prior replay | 114 ms |

These are individual local decoder runs, not end-to-end paste times or accuracy
benchmarks. They exclude initial model upload/preparation and cloud AI cleanup.
The first unprepared GPU shapes took 17.9?21.0 seconds on Cohere; hiding those
cold results would misrepresent performance. Fresh-process Cohere model loading
and short preparation took about 9?11 seconds even with the driver cache warm.

First-capture changes now prepare small, medium and maximum chunk shapes during
startup/model change and after a verified download. The status reads Preparing
model while that work runs. Recording-start warming now includes Cohere. The
selected GPU model stays resident for ten idle minutes to avoid repeating a
multi-GB upload after short pauses; CPU models retain the three-minute policy.
Switching engines, deleting a model or quitting releases either type.

Unified English now uses native GPU streaming during capture. All raw samples
remain available for full-recording fallback on failure, timeout, transport
mismatch or a long pause. Raw quiet-speech replay preserved the final word:
206 ms total decoder work, 110 ms finalization, with 2.08 seconds committed
before finalization. This is replay evidence, not a live microphone latency
guarantee. Longer speech still contains recognition errors.

Final validation: 500 Rust tests passed, six ignored; TypeScript and Vite passed.
The isolated startup-marker test selected CPU and retained recovery across a
clean exit. No installer or release was built.

Native UI validation covered full model labels at 1160 and 700 logical pixels,
dark/light controls and compact action buttons. The finish review passed its
scored visual fixes. The earlier synchronous Win32 probe sampled after
ShowWindow returned; it did not establish absence of flashes during animation.
The user subsequently reproduced that flash. WebView2's documented early
transparent background environment setting and native system-command transition
suppression have since been added. Unrelated theme saves retain the prepared
GPU model after correcting a shared-cache eviction bug.

### Follow-up: compact controls and long-recording latency

Cohere's single model is plain text rather than a one-option picker. Other
model triggers cap at 440 logical pixels, while panels retain sufficient width
or wrap to show the whole name. Whisper explicitly distinguishes compressed
Q5 Turbo, unquantized F16 Turbo and Q5 non-Turbo. Glass opacity is unchanged.

The reported 17-second Cohere capture was 125.992 seconds of speech. Production
logs confirm Vulkan: audio preparation 3,456 ms; recognition 8,546 ms; AI cleanup
with retry 3,508 ms; paste/history 54 ms; total 16,656 ms. These measurements do
not imply a short sentence takes 17 seconds on a warm GPU.

Stop-time validation now retains its resampled PCM for WAV preparation, avoiding
a second complete resample/downmix. A 143.77-second retained-audio replay measured
793 ms before versus 420 ms with reuse, excluding other preprocessing and disk
I/O. WAV serialization uses one-second PCM16 batches rather than per-sample
buffer writes. A regression test checks exact WAV-byte equality with the old
writer, unchanged raw audio, silence rejection and buffer release. This is a
bounded preparation improvement, not a measured new end-to-end latency promise.

A repeat measured 1,028 ms versus 562 ms for PCM reuse and 130 ms versus 17 ms
for legacy versus batched in-memory serialization. These are isolated timings,
not a statistical benchmark or a replacement for an actual capture measurement.

The follow-up transition probe posts native system commands asynchronously so
it can sample during animation. Across maximize/restore/minimize-to-maximize
cycles it captured 350 visible client frames; the greatest near-white fraction
in the right third was 0.46%, with no broad white frame detected. Windows does
not support reading the transitions attribute through DwmGetWindowAttribute
on this machine (E_INVALIDARG); that getter result is not evidence that the
setter failed. The application reported no transition-setting errors. These
samples do not prove every Windows/driver combination is flash-free.

With Vulkan driver discovery disabled in a child process and HTTP proxies pointed
to an unavailable loopback endpoint, the same Parakeet binary selected CPU and
correctly decoded the quiet sentence in 397 ms. This verifies a no-device fallback,
not every older CPU, driver failure mode or physically disconnected network.
