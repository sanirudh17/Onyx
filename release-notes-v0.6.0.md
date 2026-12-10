# Onyx 0.6.0

This update replaces Cohere Transcribe with Cohere's newest speech model,
Cohere Transcribe 2, in a 2.0 and a lighter 2.0 Nano version, adds local
cleanup, a small on-device model that removes filler words, stutters and
self-corrections before your text is pasted, and makes the Dictionary fix
made-up names that speech engines spell by ear. Existing settings, history,
dictionary, snippets and downloaded Parakeet and Whisper models are kept. The
old Cohere Transcribe (03-2026) model is no longer supported and its 2.4 GB
download is removed automatically.

## Cohere Transcribe 2

- Cohere Transcribe 2.0 (about 2.35 GB) and 2.0 Nano (about 528 MB) replace
  Cohere Transcribe 03-2026 on the Engine page. Choose 2.0 for the most accurate
  local recognition, or Nano for a smaller and faster model that suits computers
  without a strong graphics card.
- Both run entirely on your computer, on the graphics card through Vulkan when
  one is available and on the CPU otherwise. Downloads are checked against a
  pinned size and SHA-256 before use.
- Cohere Transcribe 2 is not a streaming model, so Onyx decodes each finished
  phrase while you keep talking. When you stop, only the last phrase is left to
  decode; in testing on a laptop RTX 4050 that took between 0.1 and 0.5 seconds
  with 2.0 and less with Nano.
- Recognition is set to English and skips word timestamps, which Onyx does not
  use, so each dictation does less work.
- If Cohere Transcribe 03-2026 was selected, Onyx switches to 2.0 automatically.
  The old model folder is deleted once at startup to free 2.4 GB; nothing else
  on disk is touched.
- The model and device that were loaded (GPU or CPU) are now written to the log,
  which helps when reporting a slow or failed dictation.

## Local cleanup

- A new Local cleanup setting on the Engine page runs a small on-device model
  (about 27 MB) after recognition. It removes filler words ("um", "uh", "you
  know"), stutters and repeated words, and self-corrections ("at 3, wait no, 4
  pm" becomes "at 4 pm"), and writes spoken email addresses and times properly.
- Apart from writing emails and times, it only removes words or changes their
  case and punctuation; it never adds words of its own. Your Dictionary words and
  snippet triggers are always kept.
- It typically finishes in about 10 to 25 milliseconds, works with every speech
  engine, and works with AI cleanup on or off. When AI cleanup is on, the AI
  receives the already tidied text.
- It is on by default and downloads automatically the first time it is needed.
  Turn it off, or delete the model, on the Engine page.
- It never holds up a dictation: if the model is missing, still loading or too
  slow, your words are pasted as heard.
- English only. Dictations in other languages and scripts are left unchanged.
  It does not run for snippets, Write Mode, or a dictation that contains a voice
  command such as "new line" or "camel case", so the command is applied exactly
  as spoken.
- The cleanup model and runtime come from Hex (MIT). Onyx additionally keeps the
  original lower case after a leading word such as "Okay, this is" and removes
  the comma left behind when a hesitation between two commas is removed ("a
  bit, uh, too much" becomes "a bit too much").

## Dictionary

- Made-up names and product names that an engine spells by ear, such as
  "Sinara", "Cinera" or "Synera" for Synara, are now corrected to your
  Dictionary spelling on every engine, with or without AI cleanup.
- Only words that sound the same as a Dictionary word, are spelled almost the
  same and are not ordinary English words are changed. Words such as "sooner",
  "sonar", "senora" and "scenery", other names such as Sinatra and Sienna, file
  names, paths and email addresses are left alone. Possessives ("Cinera's") are
  corrected as well.
- A word that is itself in your Dictionary, or is a snippet trigger, is never
  rewritten, even when it sounds like another entry.

## Engine page

- The Cohere and Local cleanup descriptions are shorter.
- Labels on the Re-download and Delete buttons and on the On and Off toggles
  are now centered on every model row at fractional display scales such as
  125%.

## Notes

- The installer is not Authenticode-signed, so Windows SmartScreen may show a
  warning. Choose More info, then Run anyway. Updates from inside Onyx are
  signed and verified.
