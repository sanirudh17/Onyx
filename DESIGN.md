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

<!-- impeccable:design-map -->
Name: Onyx
Colors: primary: voice-indigo #5e6ad2; neutral: canvas-dark rgba(6, 6, 6, 0.68); primary: voice-indigo-soft #7c86e6; neutral: canvas-light rgba(238, 243, 251, 0.72) (+3 more in the sidecar)
Fonts: Inter (title, figure, body, label); Geist Mono (mono)
Spacing: xs 4px, sm 8px, md 12px, lg 16px, xl 24px, xxl 32px
Radius: switch-thumb 6px, control 7px, switch-track 8px, panel 10px
Don't:
- Don't add bars down one side of a box, gradient text, or tinted dark canvases.
- Don't add a second opaque layer behind the content pane.
- Don't use native `<select>` popups; use Onyx's custom dropdown panels.
- Don't draw anything under a switch option.
Do:
- Do keep indigo for voice and the one primary action.
- Do keep text small; titles 18px, figures 20px at most.
- Do let pages fill the window and balance their vertical space.
- Do respect reduced motion: thumbs and markers jump, nothing animates.
Full: .impeccable/design-full.md (read a section when you need its detail)
