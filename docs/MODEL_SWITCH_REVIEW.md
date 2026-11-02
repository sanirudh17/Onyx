Historical development checkpoint. Final behavior and validation are recorded in
DESIGN.md and RELEASE_0.4.1_VALIDATION.md.

# Model switching and follow-up performance review

The 80-second capture used Whisper Q5 on CPU; it is separate from the Cohere
Vulkan measurements. The user confirmed that distinction. No project folders
or environment files mentioned inside that dictated text were deleted.

## Preparation

One worker now coalesces local-model requests. Rapid switches retain the newest
pending selection, and obsolete preparation checks stop before further synthetic
warm-up inputs. An already executing native load/kernel may still finish.
Startup, model changes, downloads and record-start use the same queue.

On discrete GPUs with sufficient reported free memory, at most one previous
model stays in brief standby. It expires for reuse after 180 seconds and is
cleaned by the periodic idle reaper. Unknown memory, integrated GPUs, small
adapters and insufficient headroom keep the single-model policy. Eligibility
requires at least 5 GiB reported total capacity (nominal 6 GB adapters report
less usable memory) and free space covering the new artifact plus 25% and
512 MiB of reserve. Native load failures discard standby before fallback.
Explicit cache release/deletion clears both models. The active model retains
the existing ten-minute GPU/three-minute CPU idle policy.

RTX 4050 local-only check, with driver caches already populated:

| Preparation | Time |
| --- | ---: |
| First Cohere load/preparation | 9,745 ms |
| First Parakeet v3 load/preparation | 2,479 ms |
| Return to prepared Cohere | 6 ms |
| Return to prepared Parakeet v3 | 7 ms |

The same retained quiet sentence was recognized identically before and after
each switch. Explicit cache release passed. These are isolated preparation
timings, excluding AI cleanup, not guaranteed cold-driver startup times.
A preceding fresh executable encountered 36 seconds of first-use Cohere
preparation; that cost remains possible when GPU pipelines are cold.

## Streaming

The pinned runtime catalog marks TDT v3 as non-streaming. Unified English
advertises native streaming and is enabled on GPU after its probe succeeds.
Segmenting a TDT recording is different from native streaming; Typr does not
label v3 as a streaming model. Hex likewise checks each model's advertised
capability before enabling its stream.

## UI and capture preparation

Cohere has static model text, not a one-option dropdown. Other model triggers
are capped at 440 logical pixels, with natural-width/wrapping menus. Whisper
labels distinguish Q5 compact Turbo, F16 unquantized Turbo and Q5 non-Turbo.
Dark glass uses 62% canvas opacity, between the two earlier rejected extremes;
native acrylic and reduced-transparency fallbacks remain intact.

PCM reuse and bounded batch WAV writing preserve the saved audio byte for byte.
See `UI_AND_BUG_FIXES_REVIEW.md` for the earlier 126-second production capture
breakdown and separate preprocessing measurements. No installer, merge, version
bump or publication is authorized by this review.
