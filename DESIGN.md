---
name: Onyx
description: Neutral glass surfaces for a focused Windows dictation utility.
colors:
  primary: "#5e6ad2"
  primary-hover: "#6872db"
  primary-subtle: "rgba(94, 106, 210, 0.12)"
  canvas-dark: "rgba(6, 6, 6, 0.68)"
  sidebar-dark: "rgba(255, 255, 255, 0.015)"
  surface-dark: "rgba(255, 255, 255, 0.035)"
  surface-hover-dark: "rgba(255, 255, 255, 0.065)"
  panel-dark: "rgba(42, 43, 46, 0.62)"
  text-dark: "#ececef"
  secondary-dark: "#b8b8be"
  tertiary-dark: "#a3a3aa"
  border-dark: "rgba(255, 255, 255, 0.075)"
  border-strong-dark: "rgba(255, 255, 255, 0.11)"
  canvas-light: "rgba(238, 243, 251, 0.72)"
  surface-light: "rgba(255, 255, 255, 0.48)"
  panel-light: "rgba(250, 250, 252, 0.62)"
  text-light: "#1b1d21"
  secondary-light: "#5f646d"
  border-light: "rgba(32, 51, 87, 0.055)"
  border-strong-light: "rgba(32, 51, 87, 0.10)"
  ready-dark: "#3ecf6e"
  error-dark: "#e5484d"
typography:
  title:
    fontFamily: "IBM Plex Sans, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "18px"
    fontWeight: 600
    letterSpacing: "-0.02em"
  body:
    fontFamily: "IBM Plex Sans, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "IBM Plex Sans, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "12px"
    fontWeight: 500
  metric:
    fontFamily: "IBM Plex Sans, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "22px"
    fontWeight: 600
rounded:
  control: "6px"
  card: "8px"
  segment: "4px"
  pill: "16px"
spacing:
  compact: "6px"
  control: "8px"
  row: "12px"
  card: "16px"
  section: "28px"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "#fff"
    rounded: "{rounded.control}"
    padding: "0 16px"
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
  button-secondary:
    backgroundColor: "{colors.surface-dark}"
    textColor: "{colors.secondary-dark}"
    rounded: "{rounded.control}"
    padding: "0 16px"
  stat-card:
    backgroundColor: "{colors.surface-dark}"
    rounded: "{rounded.card}"
    padding: "16px"
  select-trigger:
    backgroundColor: "{colors.surface-dark}"
    textColor: "{colors.text-dark}"
    rounded: "{rounded.control}"
    padding: "0 12px"
---

# Design System: Onyx

## Overview

**Creative North Star: "One continuous translucent work surface"**

Onyx keeps its established desktop utility layout and interface language: IBM Plex Sans, a labeled sidebar and restrained indigo controls. The user explicitly renamed the product from Typr to Onyx and supplied the monochrome waveform icon. Neutral black glass lets desktop color show softly through the window without turning the interface into a blue surface. The user requested Glint as a balance reference, while explicitly retaining Onyx's own appearance.

The name change is visual: the repository remains Typr and the stored application identity `com.typr.app` is preserved for upgrade compatibility. The supplied artwork is the original raster at `src/sidebar-icon.png`, duplicated as `src-tauri/icons/icon-source.png` for native icon generation; preserve its graphite rounded-square ground and light waveform instead of recoloring it to the accent.

One shared canvas sits under the sidebar and content. Quiet fills group controls; faint edges identify boundaries. Stronger opacity belongs to floating menus and dialogs so text remains readable over changing desktop content.

The icon provenance is user-supplied artwork, supplied with the Onyx rename on 2026-11-01; no generation prompt or third-party license is asserted. Earlier preview feedback confirmed improvements to glass, focus and animation. The later app-switch backdrop correction remains development-only pending preview approval; the copied local installer predates it. No completed final packaged visual QA is asserted, and another installer build or GitHub push is not authorized.

**Key Characteristics:**

- One shared neutral dark glass canvas.
- IBM Plex Sans and the existing Onyx indigo accent.
- Compact settings and readable, selectable transcript history.
- Faint resting edges and explicit keyboard focus.

## Colors

The dark palette is neutral black and white, with indigo reserved for useful state. The light theme uses a cool white canvas with dark ink. The frontmatter records the current CSS values; desktop composition changes their visible result.

### Primary

- **Onyx Indigo:** selected navigation, segmented choices, primary actions and focus. The hover sibling brightens dark-theme actions; light-theme action hover uses the darker source value (`#4f59bd`).

### Neutral

- **Black Glass:** the single app canvas; the content pane itself remains transparent.
- **Quiet Surface:** a slight white lift for fields, statistics and transcript rows, with a stronger lift on hover.
- **Floating Panel:** a denser local backing for menus, dialogs and learning prompts.
- **Bright Ink / Secondary Ink / Tertiary Ink:** main text, labels and supporting text respectively.
- **Quiet Edge / Strong Edge:** structural divisions and control boundaries respectively. Focus does not depend on these faint borders.
- **Cool White Glass:** the light-theme canvas, with dark text and ink-alpha boundaries.

**The Shared Canvas Rule.** Keep the content pane transparent over the app canvas; do not stack another opaque pane behind it.

**The Accent Has a Job Rule.** Use indigo for selection, primary actions and focus, rather than tinting the dark material blue.

## Typography

**Body and interface font:** locally bundled IBM Plex Sans, with platform sans-serif fallbacks. Regular, Medium and SemiBold weights are included. Font synthesis is disabled, so controls use real font weights rather than simulated bold. Platform automatic font smoothing is retained. No network font fetch is required.

### Hierarchy

- **Page title:** the title token; short, semibold and slightly tightened.
- **Settings group title:** semibold (14px).
- **Body and transcript:** the body token; transcript rows use a slightly looser line height (1.55).
- **Control and stat label:** the label size, with Medium for controls and SemiBold for stat labels. Stat labels use sentence case.
- **Metric:** the metric token with tabular numerals. Times also use tabular numerals.
- **Supporting detail and timestamps:** compact (11px); use secondary or tertiary ink. This small supporting type is existing utility density, not a new display treatment.

## Layout

The native main window starts centered (1160 by 720 logical pixels), with a minimum of 700 by 500. The persistent sidebar is 220px wide, collapsing to a 64px icon rail. The content pane is flexible and uses 44px top, 40px horizontal and 32px bottom padding. Individual sections scroll; Home instead gives the transcript feed the remaining height.

Home retains three peer statistics in a grid (16px gap), then its History toolbar, search and transcript rows. The feed has no enclosing frame. Settings use vertical groups separated by spacing and quiet rules; later groups start with a 30px margin and 28px top padding. Narrow-window rules wrap control groups and stack multi-column forms at their existing breakpoints. This is a desktop interface, not a separate mobile layout.

## Elevation & Depth

The native window first makes the WebView background transparent, then requests the Windows system acrylic backdrop directly through DWM (attribute 38, value 3) and extends the DWM frame through the full client area (all margins -1). DWM dark/light appearance and rounded corners follow the selected theme. This replaces the opaque-producing generic blur effect; there is no custom native tint parameter in this path. A rejected backdrop or frame-extension API switches to the opaque fallback. Material is initialized at launch and reapplied only for explicit theme changes or theme-change events. DWM owns live desktop sampling and backdrop resizing; resize, DPI and focus events do not schedule a delayed material reset. Regained focus only resynchronizes main-window visibility. The classic Accent/SWCA backend remains removed. A frameless-window `WM_NCACTIVATE` handler keeps the non-client material appearance active by forwarding `wparam=1` to `DefSubclassProc`; it changes frame painting, not keyboard or input focus. The previous preview received positive feedback, followed by a report of delayed backdrop jumps or stale background on app switches. Removing delayed reinitialization is the current development correction; its final native full-state review and packaged visual QA remain separate. The native background is seeded for the selected dark or light theme before reveal, and native minimize/maximize animations remain enabled. HTML surfaces share the system acrylic ground. Floating panels use local blur (24px) with reduced saturation (.75) and denser panel fill. Cards remain flat on hover; only their fill changes. Menu shadows communicate floating placement rather than lifting every container.

**The Real Material Rule.** Main-window translucency comes from Windows acrylic and transparent WebView surfaces. Do not simulate desktop content with decorative gradients.

Reduced-transparency preferences replace glass with solid surfaces. Forced-colors mode uses system Canvas, CanvasText and ButtonText. Native material failure also has an opaque canvas fallback.

## Shapes

Controls have gently curved edges using the control radius; cards use the slightly larger card radius. Segmented active choices use the segment radius. Thin neutral boundaries remain visible without creating a stack of bright boxes. The recording pill has a rounded silhouette, while the processing spinner is circular.

## Components

### Buttons

Primary buttons are compact, indigo and Medium weight, with white text. Action buttons and dropdown triggers center their text and icons using inline flex, a 7px gap and a shared 18px line height. Button text is wrapped in stationary label spans; supported renderers trim the text box to cap/alphabetic edges. Their minimum height is 36px, with vertical padding removed; segmented buttons use a 32px minimum. Compact History actions are an explicit exception: equal 52px widths and 28px heights, with 12px text, an 18px line height and the same restrained inset highlight. Secondary actions use a quiet fill, secondary ink and a faint edge; hover raises the fill and text. A restrained top-to-bottom light wash and subtle inset highlight carry the user-requested glass treatment on action buttons; active segments use a slightly stronger highlight. Light secondary controls use a brighter inset edge. Destructive actions retain the existing red hover state. Disabled primary buttons reduce opacity. Action buttons transition color, background, border and opacity without translation. History actions omit the opacity transition to avoid fading their compact labels. Section and menu entry fades change opacity only; preserve this behavior to avoid rasterized moving text. Keyboard focus receives a two-pixel accent-hover outline with a three-pixel offset.

### Inputs / Fields

Text fields use quiet fill, the stronger edge and the control radius. Text and caret use the current theme's ink. Placeholder text uses tertiary ink. Custom selects retain the hidden native element as their data source, while a visible trigger opens an app-styled fixed panel. Selected options use a subtle indigo fill; menu content must remain legible over the desktop. General select controls can grow to 520px. Model selectors have a compact maximum width (440px), shrinking within the available row while adjacent action buttons wrap when needed. Trigger text and options wrap long names instead of truncating them. Floating panels size to their natural content within the viewport and snap their position and width to device pixels to keep text crisp. A single available Cohere model is shown as static text, not a one-item dropdown; its hidden source select is excluded from enhancement. The summary uses body-size text (13px), a 1.4 line height and 8px block padding. Whisper model labels state quantization and precision explicitly, distinguishing compact Q5 Turbo, unquantized F16 Turbo and non-Turbo Q5.

### Navigation

The existing vertical sidebar uses labels and line SVG icons. Active navigation receives subtle indigo fill and an accent icon; hover uses a neutral fill. Collapsing preserves icon alignment while labels fade and the rail narrows. The sidebar's tiny tint difference does not make it a separate bright slab.

### Cards / Containers

Statistics use a quiet fill, card radius, faint edge and card spacing. Transcript rows use a smaller radius and compact padding (14px 16px). Their text remains selectable. History actions appear with row interaction as a uniformly sized, centered group (6px gap). Copy, Edit and Delete each use a 52px by 28px target, 12px text, an 18px line height and a 6px radius. Their quiet raised inset finish remains consistent with the controls, while the feed itself remains unframed. Edit and Delete receive a targeted 2px top padding adjustment for optical centering, while Copy keeps its existing placement. The General page's Check for updates button uses the same targeted top adjustment; this is not a global button offset.

### Segmented choices and status

Segmented choices share a faintly edged quiet track with small gaps. The active segment is indigo with white text. The existing green Ready indicator and waveform convey recording state; they are functional status cues, not a general glow treatment to apply to new controls.

### Floating messages

Menus, dialogs, learning prompts and warning/undo toasts share the theme's translucent panel fill and local blur. The dark panel is more transparent than the earlier opaque-looking menu treatment; light panels also retain translucency. Undo toasts use a stronger boundary and current-theme text, with a centered action button. Reduced-transparency and forced-colors preferences remove the toast blur and use system surfaces.

### Recording pill

The overlay is a compact separate transparent window. Its pill uses a neutral black translucent fill (rgba(8, 8, 8, .86)), local blur (16px), a faint white edge and a soft shadow. Light mode uses white fill (rgba(255, 255, 255, .92)) and a faint black edge. The waveform is solid periwinkle; processing swaps it for a spinner. Preserve readiness and state behavior alongside appearance.

## Do's and Don'ts

### Do:

- **Do** preserve the existing Onyx sidebar, mark, font and indigo accent.
- **Do** keep one shared canvas with only a subtle sidebar distinction.
- **Do** provide a visible keyboard focus ring on interactive controls.
- **Do** use custom dropdown panels and keep their labels legible.
- **Do** use opaque fallbacks when native material is unavailable or reduced transparency is requested.

### Don't:

- **Don't** introduce a blue tint into the neutral dark canvas.
- **Don't** add another background layer to the content pane.
- **Don't** wrap the transcript feed in an additional outlined container.
- **Don't** clone Glint's navigation or replace Onyx's identity.
- **Don't** use native Windows select popups in place of the app's custom menu panels.

## Approved Windows runtime behavior (final)

The final implementation uses Glint-style DWM system acrylic with a full-client
frame extension and a transparent WebView. Opening/restore from minimized uses
Glint's stable opening policy; maximize/restore between normal and maximized
states retains the native whole-window animation. These are separate paths.
The native frame keeps its active material appearance only while the window is
visible and not minimized; hidden/iconic windows deactivate normally so reopening
samples the current desktop. Input focus is never forced by that painting guard.
A main-window-only erase handler suppresses white clears during resizing.
There are no foreground repaint hooks, custom composition targets, or delayed
material reset timers. Initial reveal waits for material, fonts, and rendered
saved history/statistics. The native 1500ms safety valve retains a themed loading
surface until that first real data frame is ready.