---
name: Onyx
description: A quiet, local-first dictation app for Windows; one translucent glass surface, small type, indigo only where the voice is.
colors:
  voice-indigo: "#5e6ad2"
  voice-indigo-soft: "#7c86e6"
  canvas-dark: "rgba(6, 6, 6, 0.68)"
  canvas-light: "rgba(238, 243, 251, 0.72)"
  text: "#ececef"
  text-secondary: "#b8b8be"
  text-tertiary: "#a3a3aa"
  wash: "rgba(255, 255, 255, 0.045)"
  card: "rgba(255, 255, 255, 0.025)"
  hairline: "rgba(255, 255, 255, 0.07)"
  track: "rgba(0, 0, 0, 0.22)"
  success: "#3ecf6e"
  danger: "#e5484d"
typography:
  title:
    fontFamily: "Inter, Segoe UI Variable Text, system-ui, sans-serif"
    fontSize: "18px"
    fontWeight: 600
    lineHeight: 1.25
    letterSpacing: "-0.015em"
  figure:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: 1.1
    letterSpacing: "-0.02em"
  body:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1
  mono:
    fontFamily: "Geist Mono, ui-monospace, Consolas, monospace"
    fontSize: "10.5px"
    fontWeight: 400
    lineHeight: 1.3
rounded:
  switch-thumb: "6px"
  control: "7px"
  switch-track: "8px"
  panel: "10px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  xxl: "32px"
components:
  button-primary:
    backgroundColor: "{colors.voice-indigo}"
    textColor: "#ffffff"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    padding: "0 12px"
    height: "26px"
  button-secondary:
    backgroundColor: "transparent"
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    padding: "0 12px"
    height: "26px"
  switch-track:
    backgroundColor: "{colors.track}"
    rounded: "{rounded.switch-track}"
    padding: "2px"
  switch-option:
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.switch-thumb}"
    padding: "0 12px"
    height: "24px"
  icon-button:
    backgroundColor: "transparent"
    textColor: "{colors.text-secondary}"
    rounded: "6px"
    size: "26px"
  panel:
    backgroundColor: "{colors.card}"
    rounded: "{rounded.panel}"
---

# Design System: Onyx

## Overview

Onyx is a tool people visit briefly between dictations, so the window is quiet, small and exact. One translucent glass canvas (Windows acrylic, switchable off) holds the sidebar and the page; nothing stacks a second opaque layer behind content. Type is small (13px body, 18px titles), numbers are modest, and surfaces are separated by faint hairlines and light washes rather than shadows. Pages fill the window and keep equal air above and below their content.

North star: **one quiet surface, and the voice is the only colour.**

## Colors

- **Indigo means voice.** `voice-indigo` appears where the user's speech is: the recording pill's lit dots, kept-recording marks, the waveform's played part, the activity calendar, the busiest-hour bar, and the single primary action of a page. Navigation, selection, switches and decorative icons stay neutral.
- **Neutrals are light on glass.** Nearer surfaces are lighter washes of white (`wash`, `card`); edges are `hairline`. Muted text is a lighter weight of the same ink, never a blue-tinted grey.
- **Light theme** mirrors this with a white frost and ink-tinted washes.

## Typography

Inter (hinted builds, for crisp 11-13px text on Windows) carries every interface role. Geist Mono carries shortcuts, times and small counts. No display face: hierarchy comes from 600 weight and modest size steps (10.5 / 12 / 13 / 18 / 20px). Labels inside buttons are trimmed to cap height (`text-box: trim-both cap alphabetic`) so they sit exactly centred.

## Layout

- Sidebar 220px (64px collapsed): app pages (Home, History, Insights, AI, Engine, Recording, Dictionary, Snippets), Settings at the foot. Settings holds General, Commands and Appearance.
- Page gutters scale with the window (`clamp(24px, 3.2vw, 56px)`); no fixed content width.
- Home and Insights centre their content block vertically so space above and below is equal; History is a framed two-pane split that fills the height.
- Spacing on a 4px scale; tight inside groups (4-8px), generous between groups (24-32px).

## Elevation & Depth

Depth by light, not shadow. Panels are `card` with a `hairline`. The only shadows are the switch thumb (a soft 1-2px drop) and the recording pill. Hover adds a `wash`; nothing floats on scroll.

## Shapes

Small, consistent radii: 6px thumbs and icon buttons, 7px controls, 8px switch tracks, 10px panels. Keycaps are 5px. No pills for containers.

## Components

- **Option switch:** a recessed `track` holding options; a raised, softly lit thumb glides to the chosen one (240ms), gives slightly while pressed, and the chosen label brightens. No colour fill, no marks under labels. Settings tabs use the same control.
- **Buttons:** 26px; primary is indigo (one per page), secondary is outlined. Hover lifts 1px (140ms in, 200ms out); press sinks 1px and scales to 0.985 (90ms).
- **Icon buttons:** 26px squares with Hugeicons at 14px (stroke 1.5).
- **Sidebar marker:** a neutral wash that glides between pages.
- **History:** list rows (time in Geist Mono, two-line preview, words, microphone mark when a recording is kept) and a frameless reading pane with one meta line, a scrubbable waveform and the text at 13px.
- **Recording pill:** a dark rounded island with a dot scope; resting dots are neutral, voice energy lights them indigo; it wipes out when the text lands.

## Do's and Don'ts

- Do keep indigo for voice and the one primary action.
- Do keep text small; titles 18px, figures 20px at most.
- Do let pages fill the window and balance their vertical space.
- Do respect reduced motion: thumbs and markers jump, nothing animates.
- Don't add bars down one side of a box, gradient text, or tinted dark canvases.
- Don't add a second opaque layer behind the content pane.
- Don't use native `<select>` popups; use Onyx's custom dropdown panels.
- Don't draw anything under a switch option.
