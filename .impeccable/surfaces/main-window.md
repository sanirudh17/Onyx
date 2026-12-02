# Main window material refinement

## Direction contract

THESIS: One continuous translucent work surface. Remove the double background
layer that darkened the content pane and avoid nested outlined boxes in Home.

OWN-WORLD: Retain IBM Plex Sans, Onyx's indigo accent, compact controls and
navigation. Dark glass is neutral black, without a blue material tint. Indigo
belongs to selected controls and focus. Light glass uses a white tint.
Sidebar tint is barely distinct from the shared canvas. Surface fills establish
groups; hairlines are quiet. Keyboard focus remains explicit.

STORY: The user sees the app's state, changes a setting, and returns to dictation.
History remains readable and available without presenting a stack of frames.

FIRST VIEWPORT: Existing 1160 by 720 centered window; established sidebar on the
left, Home title and three statistics across the content area, then history
search and a scrolling list. Preserve content and density; no new hero or layout.

FORM: Pinned incumbent desktop utility layout, not a replacement concept. Seed
key: not applicable; the user's screenshot and subsequent feedback pin the form.
Approved effect: native Windows acrylic. Requested correction: unified canvas,
very subtle sidebar distinction, and barely visible neutral borders around
controls and cards. Borders should remain subtle rather than disappear entirely.

Latest user feedback: increase background visibility while retaining neutral
black glass, raise border contrast mildly, remove legacy model choices, and fix
the recording pill disappearing. The black canvas now uses 68% CSS opacity rather
than stacking opaque layers over the compositor. Structural/control borders use
7.5%/11% white in dark mode. Main-window acrylic uses transparent-before-effect setup without full-client DWM extension.

## Combined skill application

Impeccable covers state behavior, theme consistency, contrast and final native
review. Design Taste's app-screen guidance covers neutral darks, one shared
ground, calm numeric typography, compact controls and restrained separators.
Taste sheet: True-black flat, seed 1931615004. One shell redraw was made because
the no-sidebar result contradicted the user's existing labeled sidebar. The
subsequent T-frame is also not adopted: the user's existing open-plane shell is
pinned. Preserve IBM Plex Sans, real History data and the existing indigo accent.
The user's explicit native-glass request overrides Taste's generic glass ban;
the existing approved accent overrides its generic indigo ban. No new page, sample data or phone experience is introduced. The user explicitly renamed the product Onyx and supplied the monochrome waveform icon on 2026-11-01.

Home's question: find and reuse the recent dictation. Settings' question: choose
the engine, cleanup behavior or recording preference. The recognizable product
elements remain the Onyx mark, recording state and waveform, rather than a new
visual motif. Home's metrics stay secondary to History.

Current polish: center button labels, quiet glass control highlights, translucent menus and toasts in both themes. Preserve repository URLs, application identity and stored data for upgrade compatibility.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

## Evidence

User feedback screenshot:
`C:\Users\sanir\AppData\Local\com.glint.app\attachments\glint-015296b4a0c235da-541588.png`.
The screenshot is feedback on the earlier build, not evidence of the correction.
Capture the corrected native window in dark and light themes before review.

Latest reference: Glint glint-abdac2243c7c8b72-822987.png and Onyx glint-68bfac9611d9814b-920071.png in the user attachment directory. The user confirmed the pill appears and wants Onyx to retain its identity. Subsequent feedback found 76% too opaque, after 48% had been too transparent. The current midpoint is 68%, pending follow-up native captures. Single-model Cohere uses static text; model pickers cap at 440 logical pixels with complete wrapping labels.

## 2026-12-01 pass: Home, History, keycaps, pickers, pill

User feedback: the refreshed Home leaned too far toward FluidVoice (greeting,
streak, stat strip); the previous Home had more room and read better. History
felt bloated next to Hex. Requests taken from Hex: raised keycaps for
shortcuts, a Shortcut mode picker (Hold or double-tap, Hold, Tap, Double-tap)
with key/recording timelines, a Sounds picker (volume + presets, preview), a
configurable paste-again shortcut, and a thinner pill.

- Home: "Press [keys] and talk." headline with large keycaps beside a small
  dot-field mark that echoes the pill (breathes at rest, follows the live
  level while recording). Three totals from the previous Home (dictations,
  words, average pace) in one hairline band, then a borderless Recent list.
  No greeting, streak or time-saved on Home; those stay in Insights.
- History: unboxed list (one-line title, "Dictation · app", short age) beside
  one reading card: text, recording, raw transcript, then a facts table
  (application, processing, speech model, length, latency, recording).
- Recording lanes use Onyx indigo rather than Hex's red; hatching = hands-free.
- Pill: 136×26 capsule (was 116×34, 12px radius), 32×5 dot field, waveform
  line with glow; opens from a dot via clip-path and closes back to one.
