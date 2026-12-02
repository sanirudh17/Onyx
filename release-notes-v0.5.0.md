# Onyx 0.5.0

This release redesigns Onyx, adds on-device and Gemini AI cleanup, a new recording
pill, interface sounds, History playback and Insights, and makes dictation faster,
more reliable and lighter on your computer. Existing settings, history, dictionary,
snippets and downloaded models are kept.

## A redesigned app

- New layout with dedicated pages for Home, History, Insights, AI, Engine, Recording,
  Dictionary and Snippets, and a Settings page with General, Commands and Appearance.
- Home shows your totals and most recent dictations, with copy, playback and delete.
- Insights shows time saved compared with typing, personal bests, the last 30 days,
  your streak and when in the day you dictate.
- Cleaner typography, refined option switches with a sliding highlight, and labels
  centred precisely at every display scale.
- Page descriptions now say exactly what each page contains.
- Settings text uses the full width of the window instead of wrapping early.
- Glass dialogs that show the page behind them faintly, a minimal volume slider,
  and quieter, consistent keyboard focus rings throughout the app.
- New Acrylic setting to turn the glass window background off. Switching it no
  longer flashes the window transparent.
- Scrolling no longer shows blank areas that fill in a moment later.

## Recording pill

- A new compact dot-matrix pill. While you speak, a rope swells with your voice and
  reacts to loud and quiet moments and to pitch. In silence it rests as a calm line.
- While Onyx processes, the rope turns slowly; the pill closes as the text arrives.
- Fixed the pill occasionally reappearing for a moment after it had closed.
- Fixed the pill's visualizer freezing for the rest of a dictation after a missed update.

## Sounds and other audio

- Optional sounds when dictation starts, stops or fails, with four presets (Click,
  Thock, Classic, Soft), adjustable volume and previews.
- Sounds now play reliably after a Bluetooth headset switches profiles or when the
  default output device changes, and overlapping sounds no longer cut each other off.
- While dictating, Onyx can pause playing media (default), mute or lower other apps,
  or leave them alone. Only what Onyx changed is restored when you stop.

## Dictation

- Four shortcut modes: Tap, Hold, Double-tap, and Both (hold for a quick note,
  double-tap for hands-free).
- Paste again: Ctrl+Alt+V inserts your last dictation again, even while recording.
- Skip long pauses shortens long silences before recognition so results arrive
  sooner, keeping every word.
- Short accidental presses with nothing said now close quietly instead of showing an
  error, playing the error sound and saving a recording to retry. Longer silent
  recordings still warn you, since they can point to a microphone problem.
- A model that has not been downloaded is reported before recording starts.
- Switching between Parakeet and Cohere is instant from the Engine page, and the first
  Cohere dictation after a switch is much faster.

## AI cleanup and editing

- New On-device provider: AI cleanup with the S1-mini model running locally through
  llama.cpp with Vulkan acceleration. No network, no API key, typically well under a
  second per dictation.
- New Gemini provider (Google AI Studio, free API key) for cleanup, Prompt Mode and
  Write Mode. Busy models fall back to a faster one automatically.
- AI cleanup now genuinely removes filler words, false starts and self-corrections,
  with an Editing setting (Clean or Light) and guards that protect names, numbers,
  negations and meaning.
- Cleanups that add quotation marks you did not dictate are rejected, and on-device
  cleanup restores names it would otherwise have changed.
- Long on-device cleanups are laid out in shorter, balanced paragraphs.
- Prompt Mode can use its own provider and model.
- Removed the experimental coding-agent providers; saved choices move to Groq.

## Dictionary learning

- Learning from corrections now works reliably, including in Edge and Chrome text
  boxes and chat composers, and for fixes made with Backspace.
- Technical terms and names with digits can be learned.
- The suggestion appears as a compact single-line prompt.

## History

- Recordings can be kept for seven days and played back from History, with a
  waveform player. Kept recordings are deleted with their entry, by Clear local data,
  and after seven days.
- A reading pane shows each dictation's raw transcript, the app it went to, the
  speech model, processing time and latency, with editing and undoable delete.
- Search now matches whole words in any order, supports "quoted phrases", and
  highlights matches. Export uses the same results as the list.
- One Export button with a menu for JSON or Markdown. Exported files are named
  onyx-history.

## Accuracy of totals

- Home totals no longer drop to zero while a History search finds nothing.
- Home and Insights now report the same average pace, in real words per minute.
- The longest streak covers your whole history, and Insights refreshes its dates when
  opened, so a window left open past midnight shows today's numbers.
- After Clear local data, History's count and reading pane reset immediately.

## Performance and resource use

- With the window hidden in the tray, Onyx's background CPU use dropped to about one
  percent of one core. Background checks now pause while the window is hidden.
- Memory use at idle is much lower: the second local speech model is prepared only
  when you open the Engine page and is released after ten minutes, instead of being
  held all day. The selected model is still preloaded and kept warm.
- The sound output sleeps after a short silence so the audio device can idle, and
  idle windows no longer wake many times a second.

## Notes

- Whisper now runs on the same Vulkan or CPU backend as Parakeet and Cohere; the
  separate NVIDIA download is no longer needed.
- The installer is not Authenticode-signed, so Windows SmartScreen may show a warning.
  Choose More info, then Run anyway. Updates from inside Onyx are signed and verified.
