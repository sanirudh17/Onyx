---
version: 1
slug: "index-html"
primary_target: "index.html"
related_targets: ["src/style.css","src/overlay.html","src/learning.html"]
---

# Main window refresh (branch onyx-ui-refresh)

Mode: Operate. The visitor sets Onyx up, reviews and replays what they said, and
goes back to dictating in another app.

## Direction contract

THESIS: A quiet instrument case for your voice. App pages (Home, History,
Insights, Dictionary, Snippets) are separated from Settings, which becomes one
dedicated page with its own section bar. It refuses the settings-sprawl sidebar
where every switch is a top-level destination.

OWN-WORLD: Neutral black acrylic glass (light: white frost). Depth by light:
nearer surfaces are lighter white washes with faint white hairlines, no colored
tint. Onyx indigo #5e6ad2 marks selection, the sliding thumbs and focus only.
Geist for interface text, Geist Mono for numbers and shortcuts, Geist Serif for
page titles and the Insights summary sentence. Hugeicons stroke icons at 1.5.
Radii: 8 controls, 12 panels. Motion: thumbs and nav marker glide 220 ms on an
exponential ease-out; pages fade and lift 6 px in 180 ms; all of it rests under
reduced motion.

STORY: The user sees whether Onyx is ready and how to start, finds any past
dictation and replays its audio, sees how much they have dictated, and changes
a setting without hunting.

FIRST VIEWPORT: 1160 by 720 window. Left: 212 px sidebar with mark, status chip,
app pages, then Settings and collapse at the foot. Right: serif greeting
title, the shortcut to start dictating, three numbers, then the five most recent
dictations with play and copy, and a link to all History.

FORM: The incumbent desktop utility layout, restructured. seed: none (pinned).
"I want to incorporate a dedicated settings page, a dedicated history page, and
dedicated insights page", "Take a look into what font Xeron uses", "a smooth
slider animation going from one option to another option", "it should still
say the same honor the homage of our original app".

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

## Recording pill

Dot scope (user's choice): a dark rounded island holding a field of dots that
brighten with the voice level while recording, a soft sweep while processing,
and a 300 ms wipe when the text lands. Indigo light on near-black.

## Dictionary suggestion

Rounded rectangle (12 px), centred button labels, presses scale to 0.97.
