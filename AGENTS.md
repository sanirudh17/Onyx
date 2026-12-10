# Onyx — Agent Reference

This file is for future coding agents (and humans) working on Typr. It captures invariants that have caused regressions.

## 1. Window must launch centered — every time

**Requirement:** Fresh launch *and* re-show from tray/background must appear in the middle of the screen. No top-left drift.

**Implementation (do not remove):**
- `src-tauri/src/main.rs` setup builds the `main` window dynamically via
  `WebviewWindowBuilder` (1160×720, min 700×500, frameless, `center()`,
  `visible(false)` + deferred show via `show_main_window` once DOM is painted)
  — NOT a static `tauri.conf.json` entry, so the native `background_color` and
  the `__TYPR_BOOT__` init script can be seeded per-launch from settings.
  Starting hidden and revealing on double-rAF after `loadSettings()` completely
  eliminates the cold-start WebView2 blank/black screen and layout flash; a
  Rust safety valve (1500ms) guarantees the window shows even if script fails.
- `src-tauri/src/main.rs` → explicit `window.center()` before `window.show()` in:
  1. `show_main_window` command and safety valve (non-`--hidden` path)
  2. tray `on_menu_event("show")`
  3. `on_tray_icon_event` left-click
- `src-tauri/src/main.rs` → `try_focus_existing_window()` for the second-process case (single-instance mutex `Local\TyprSingleInstanceMutex`). Second launch of `onyx.exe` while hidden to tray must find the existing `"Onyx"` HWND (with a legacy `"Typr"` fallback) via `FindWindowW`, `ShowWindow(SW_RESTORE)`, `SetWindowPos` centered at `(screen_w-1160)/2, (screen_h-720)/2`, `SetForegroundWindow`. Otherwise the user sees "nothing happened".

If you change window size, update both `tauri.conf.json` and the `win_w/win_h` constants in `try_focus_existing_window`.

## 2. AI prompts — anti-quote / anti-camelCase / intelligent layout

All LLM prompts in `src-tauri/src/ai_postprocess.rs` must:

- `NEVER add quotation marks` around ordinary phrases and `NEVER join` separate words into camelCase/PascalCase/snake_case unless the user explicitly said a casing command (`"camel case ..."`) or dictated a path with separators (`"src slash main dot rs"`). Regression reference: `"quick overlay button"` → must stay 3 words, never `"quick overlay button"` or `quickOverlayButton`.
- Format intelligently and automatically: long/multi-topic → short paragraphs (blank line), enumeration → `"- "` bullets. Do not force single paragraph, do not add bullets/headings to single thought. Each Auto profile (Messaging, Email, Professional, Developer) and `CLEANUP_PROMPT` + `PROMPT_MODE_NATURAL` carries its own variant — see tests `test_cleanup_prompt_guards_*`, `test_developer_prompt_guards_*`, `test_auto_prompts_all_guard_*`.
- Preserve `NEVER_REFUSE_CLAUSE` ordering: `build_system_prompt(base, tone, format, custom)` = base + `NEVER_REFUSE_CLAUSE` + style suffix, contract before style.

Tests: `cargo test --lib` must stay at 329+ passing (prompt/command/dictionary/window guard tests included). Do not weaken guards to make a prompt "shorter".

## 3. Native `<select>` dropdowns are banned

All `<select>` elements must use the custom dark panel that matches `.app-picker-panel` (`src/style.css` → `.custom-select*`). Native Windows grey dropdown is a regression (see GH screenshots).

- `src/main.ts` → `enhanceSelect()` / `initCustomSelects()` wraps every `select` (mic, Whisper model, Parakeet model, AI model, `auto-context-override`, `app-rule-category`). Native element is `display:none` source of truth; trigger + `position:fixed` panel appended to `body`.
- After any programmatic `select.value = ...` call `syncCustomSelectDisplay(select)` (or `MutationObserver` will miss it). Already wired in `populateMics`, `setParakeetModel`, `setAiModel`, `loadSettings`.
- Panel positioning via `positionCustomPanel()` with flip-above logic; `closeAllCustomSelects()` on `mousedown` outside, `Escape`, `resize`, `scroll`.

## 4. Checking changes

- TypeScript: `C:\Users\sanir\Typr\node_modules\.bin\tsc.cmd --noEmit --project tsconfig.json` (or `npx tsc`) — must be clean.
- Frontend: `vite build` — must succeed (catches `style.css` stray `}`).
- Rust: `cargo test --lib` (needs dummy `src-tauri/binaries/*.dll` + `whisper-*.exe` placeholders if `tauri.conf.json` resources are missing). Current baseline: 576 passed.
- Local cleanup crate: `cargo test -p onyx-cleanup` (its own tests are not part of `--lib`). Real-model check: `cargo run --release -p onyx-cleanup --example eval -- <models-folder>`.
- Do not edit `package.json` manually for deps — use install command.

## 5. The lib must not link `tauri-plugin-notification`

Failure toasts must reach the user even when the main window is hidden (background/tray
dictation), so they are mirrored to a system notification — but the plugin call lives in
the **binary** (`src-tauri/src/main.rs` setup listens for the `show-notification` event and
calls `app.notification()...show()`), never in the lib. Linking the plugin (its Windows
`tauri-winrt-notification` backend) into the lib breaks the **unit-test binary at process
load** (`STATUS_ENTRYPOINT_NOT_FOUND`, no test even runs; bisected 2026-10-06). The lib
(`recorder.rs::notify_user`, `audio.rs` warnings) only emits `show-toast` /
`show-notification` events.

## 6. Local cleanup is Hex's tagger, kept verbatim in its own crate

`src-tauri/crates/onyx-cleanup` is Hex's CleanupTaggerV3.1 runtime (MIT,
`anomalyco/hex` `src/dictation/cleanup` at df55a43c) in a separate **edition
2024** crate (Hex uses let chains; Onyx is edition 2021). Onyx re-exports it as
`typr_lib::cleanup_tagger`. Only `shim.rs` and `lib.rs` are Onyx code; keep the
rest byte-comparable with upstream so later Hex fixes can be diffed in.

- It runs after the dictionary pass (`recorder.rs` STAGE 2b) and before AI /
  deterministic cleanup, never for standalone snippets or Write Mode.
- It is fail-open with a hard deadline (350 ms warm, 1 s while loading): a
  missing, slow or failing model pastes the words as heard. Do not make the
  recorder wait on it longer.
- Every enabled dictionary spelling and snippet trigger is passed as a
  protected term (`Dictionary::protected_terms`, uncapped).
- English only (`looks_english` skips other scripts).
- `lib.rs::repair` fixes two rendering artifacts in Onyx code, not upstream:
  a capital after a leading comma ("Okay, This") and the comma left where a
  hesitation between two commas was removed ("a bit, too much"). The model downloads on
  demand (27 MB, SHA-256 pinned) into `<app dir>/cleanup-v3/`.

## 7. Cohere Transcribe 2 is not a streaming model

Cohere Transcribe 2 / 2 Nano (`cohere_v2`, transcribe.cpp 0.6.0) decode whole
clips; upstream lists streaming as unsupported. Onyx gets low release latency
from `gguf_asr::BufferedLive` (decode finished chunks while the user talks).
Runs use `language = en` and `TimestampKind::None` (`gguf_asr::run_options`);
`Auto` would run the word-alignment heads on every dictation for nothing.
Cohere 1 (03-2026) is removed from the app; only a saved `03_2026` setting
value is still mapped to `2.0` so old configs load, and its old 2.4 GB folder
is deleted once at startup (`transcribe_cohere::remove_retired_model`).
