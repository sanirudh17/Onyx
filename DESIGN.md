---
name: Onyx
description: A quiet, local-first dictation app for Windows; one translucent glass surface, small type, indigo only where the voice is.
colors:
  voice-indigo: "#5e6ad2"
  voice-indigo-soft: "#7c86e6"
  canvas-dark: "rgba(6, 6, 6, 0.68)"
  text: "#ececef"
  text-secondary: "#b8b8be"
  text-tertiary: "#a3a3aa"
  wash: "rgba(255, 255, 255, 0.045)"
  card: "rgba(255, 255, 255, 0.025)"
  hairline: "rgba(255, 255, 255, 0.07)"
  track: "rgba(0, 0, 0, 0.22)"
typography:
  title:
    fontFamily: "Inter, sans-serif"
    fontSize: "18px"
    fontWeight: 600
    lineHeight: 1.25
    letterSpacing: "-0.015em"
  figure:
    fontFamily: "Inter, sans-serif"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: 1.1
    letterSpacing: "-0.02em"
  body:
    fontFamily: "Inter, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "Inter, sans-serif"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1
  mono:
    fontFamily: "Geist Mono, monospace"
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
    padding: "0 16px"
    height: "30px"
  button-secondary:
    backgroundColor: "transparent"
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "30px"
  switch-track:
    backgroundColor: "{colors.track}"
    rounded: "{rounded.switch-track}"
    padding: "3px"
  switch-option:
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.switch-thumb}"
    padding: "0 16px"
    height: "28px"
  icon-button:
    backgroundColor: "transparent"
    textColor: "{colors.text-secondary}"
    rounded: "6px"
    size: "28px"
  panel:
    backgroundColor: "{colors.card}"
    rounded: "{rounded.panel}"
---

# Design System: Onyx

<!-- impeccable:design-map -->
Name: Onyx
Colors: primary: voice-indigo #5e6ad2; neutral: canvas-dark rgba(6, 6, 6, 0.68); primary: voice-indigo-soft #7c86e6 (+3 more in the sidecar)
Fonts: Inter (title, figure, body, label); Geist Mono (mono)
Spacing: xs 4px, sm 8px, md 12px, lg 16px, xl 24px, xxl 32px
Radius: switch-thumb 6px, control 7px, switch-track 8px, panel 10px
Rules: indigo only for voice and the one primary action; titles 18px, figures 20px at most; no native <select> popups.
Full: .impeccable/design-full.md (read a section when you need its detail)
