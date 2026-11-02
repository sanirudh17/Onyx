# Onyx

Onyx is a Windows dictation app for people writing into other applications.
Parakeet and Cohere use local GPU acceleration with CPU fallback. Whisper runs
on CPU, with optional NVIDIA support.
Cloud recognition and AI cleanup are explicit existing choices. Write Mode
rewrites a verified selection. Dictionary suggestions require confirmation.

The interface prioritizes fast access to engine, cleanup and recording settings,
and reliable access to completed transcripts in History. It uses IBM Plex Sans,
the existing indigo accent, compact controls and the established sidebar.

The user requested native translucent glass in both themes, with actual desktop
content visible through the main window. They approved the initial glass effect
but rejected the lighter sidebar, darker main pane and conspicuous white box
outlines in Home. Maintain one shared glass canvas with a subtle sidebar tint,
quiet separators and filled controls. Preserve keyboard focus visibility,
custom dropdowns, centered launch and deferred reveal.

Scope: the existing desktop app, minimum 700 by 500 logical pixels; no mobile
layout or new branding. This worktree is for development review only. Release
builds, merging and publishing require the user's later approval.

Reference surfaces: the user's Glint and Seek implementations. Reuse visual
principles from those apps while retaining Onyx's navigation and typography.

Accuracy and speed depend on recordings and hardware. Windows accessibility
cannot expose every third-party text field. Do not promise perfect recognition,
universal learning observation, or measured performance for untested engines.
