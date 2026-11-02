Historical development checkpoint. Final behavior and validation are recorded in
DESIGN.md and RELEASE_0.4.1_VALIDATION.md.

# Final polish follow-up

Worktree: `UI-and-bug-fixes`. No merge, release installer, version bump or
publication. TypeScript, Vite and 504 Rust library tests pass; six tests remain
explicitly ignored. The development binary compiled successfully.

## Window and visual changes

- Dark canvas tint is 68%, a small increase from the user's approved 62% glass.
- Native Windows animations are enabled again. Forced suppression had made
  minimize/maximize abrupt without solving the reported right-side flash.
- Following MonoCode's Windows material ordering, the transparent WebView is
  configured before acrylic. The extra full-client DWM frame extension is gone.
- The hidden launch starts with a theme-colored native background, retains
  paint-gated reveal/centering, and still seeds WebView2's early background.
- Both tray show paths reconcile native visibility before centering/restoring.

Reference: [MonoCode window implementation](https://github.com/hardbeat920/monocode/blob/cc6f4e1/src-tauri/src/window.rs).
This review used commit `cc6f4e1`. The earlier 350-frame probe predates these
animation changes and must not be presented as validation of the new transitions.

## Cleanup

Prose cleanup now collapses bounded grammatical restarts, including repeated
relative-clause attempts with one clearly abandoned malformed fragment. The
validator recognizes the same repair instead of restoring every failed start.
Completed qualifiers, names, numbers, negations, quotations and literal terminal
commands remain protected. Regression tests cover both the reported pattern and
cases where deletion must be rejected. This does not authorize general paraphrase.

## Model switching

The previous cache comparison measured prepared returns in 6–7 ms. The brief
standby now lasts three minutes with free-memory checks and pressure eviction.
CPU Whisper can park one prepared GGUF model; CUDA Whisper releases it for VRAM.
Whisper startup waits can be interrupted before the stop operation acquires its
startup lock. A regression test proves stop invalidation is delivered while that
lock is held. Inference servers are not stopped underneath an active capture.

The final repeat of the v3 switch benchmark could not complete because the
installed v3 artifact had been removed during testing. The application reports
that missing file; it does not silently download a 740 MB replacement. Unified
English remains installed. Earlier successful v3 measurements remain historical.

## Editable interface compatibility

The installed MonoCode Native preview exposes an editable ValuePattern but no
TextPattern selection API. Typr now also handles positively focused edit controls
when AccessKit reports the root window as globally focused, permits brief lazy
accessibility activation, recognizes legacy MSAA editors, and falls back to its
owner-checked copy bridge when a verified editable TextPattern omits selection.
Value-based correction observation uses the same compatibility path.

The live MonoCode rewrite check was not completed: its window restarted during
the test and later focus checks aborted before typing. No chat message was sent.
Read-only/password fields, actual terminals and applications exposing no usable
editable accessibility interface remain excluded. Universal automatic correction
learning or in-place rewriting has not been established and is not claimed.


## Onyx release candidate, 2026-11-01

The product is now Onyx, using the user's supplied monochrome waveform artwork.
The Rust crate, repository URL, single-instance mutex, application identifier,
profile directory and updater key stay stable to preserve existing installations.
The Windows executable is onyx.exe; all visible window/tray labels say Onyx.
MSI retains the previous UpgradeCode; NSIS recognizes the verified old Typr
installation and uses its /UPDATE uninstaller to preserve application data.

Dropdowns use 80% dark / 84% light panel tint, native canvas remains 68% black.
Menus, in-app warning/undo toasts and learning prompts share the glass tokens.
Windows system notifications remain styled by Windows. Buttons use centered
inline-flex text with a unit line height and quiet inset glass highlights.

Missing model files are rejected before cache eviction or driver initialization.
The preparation indicator is scoped to the selected installed model. GGUF
removal releases only the requested model on a blocking worker; Whisper removal
also unlinks files off the UI thread. The button reports Removing while waiting.
Native work already executing may still need to finish before weights are released.

The recording pill now acknowledges a rendered, measurable visible frame.
Merely fetching state no longer keeps a hidden document's health check alive.
A bounded IPC wait lets polling recover from a stalled request; the existing
watchdog recreates unresponsive pills without interrupting the recording.

Explicit adjacent phrase corrections with the same noun, such as a night theme,
I meant a light theme, are normalized in both cleanup output and its fidelity
reference. The repair is bounded, excludes quoted/literal text, numbers, names,
negations and completed sentences, and adds no network call. Raw/terminal modes
retain their existing literal contract. This is not general intent inference.

CPU release code targets AVX2/FMA/F16C without host-specific AVX-512 tuning;
AVX2-capable x64 hardware is required for the bundled local runtime. GPU uses
Vulkan with CPU fallback. Clean driver shader compilation still has a real cold
cost and cannot be promised instant on every machine.

Publication is on hold: the user requested to review the packaged release first.


## Follow-up reported during candidate review

The user reports weaker maximized glass and solid inactive-window material.
These remain release blockers pending native verification. A debounced material
refresh after resize, DPI and focus transitions is being tested; it does not
establish that Windows inactive-backdrop behavior is corrected. The initial
multi-shape batch warm-up has been reduced to Hex's single 24,000-sample probe,
with Unified streaming retaining its separate probe. The previous signed local
candidate predates these follow-up changes and must not be published as final.

The follow-up now uses native background blur instead of activation-dependent
Desktop Acrylic, retaining CSS tint and debounced transition refresh. This change
requires a new packaged candidate and active/inactive/maximized visual checks.


Latest development preview uses Glint origin/main material.rs's direct system
acrylic plus full-client DWM extension. The previous Effect::Blur preview was
visibly opaque and has been replaced. Windowed native capture confirms backdrop
visibility again. History actions are equal 52 x 28 pixels with 11px text.
The maximize probe correctly skipped because the user was recording; no
maximized verification is claimed. New installer validation remains pending.


## Latest timing and material follow-up

The user log showed Unified English initially on Vulkan, followed by a CPU
reload after a zero-token chunk triggered the general decode-error fallback.
The 89.646-second capture then spent 8725ms in recognition and 3701ms in AI
fallback, totaling 13693ms. The 8.552-second capture totaled 2182ms. These are
unequal-duration inputs, not a matched cold/warm benchmark.

CPU retry now applies only to errors returned by native session creation or
execution; recognition-quality validation does not evict the healthy GPU model.
Seven gguf_asr tests passed, including the new GPU-retention regression test.

The inactive-window material prototype uses classic native acrylic while the
window is unfocused; focused windows retain Glint's system acrylic. Native
composition entry points are resolved dynamically, with a system-material
fallback. This needs active/inactive native visual confirmation. Resize healing
no longer repeatedly resets WebView background/theme, and waits 350ms after the
last resize. Button labels use a 16px line box with optical bottom padding;
History labels use 12px text and no opacity transition. Frontend build passed.


## Inactive prototype rollback

The classic-acrylic inactive branch exposed sharp underlying text in native QA
and user screenshots. It is removed, not shipped as a successful fix. All states
now use the same Glint-style system DWM acrylic path; focus loss does not switch
or recreate its material. OS-controlled inactive solid fallback has not been
proven eliminated. No packaged release is approved from this experiment.

The latest preview consolidates label rules to 18px line-height, zero vertical
padding and 12px History text; dropdown tint is 68% dark / 72% light. The native
preview built and launched successfully. Frontend build and GPU-retention tests
passed. A new release installer has not been generated from these latest edits.


## Development-only transition follow-up

After approving the local installer, the user reported a delayed backdrop jump
and stale/white background when switching apps. The 350ms resize/focus material
refresh has been removed. DWM now owns continuous resizing/background updates;
material initialization runs at launch and explicit theme changes only. Native
minimize/maximize animation and visibility safeguards remain. The prior local
installer predates this change and is not the approved final delivery. The user
requested development-preview review before any further installer build.
