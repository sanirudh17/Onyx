# Onyx 0.5.1

This update makes the Dictionary fix misheard words on every engine and cleanup
option, removes the theme-switch flash, makes History waveforms appear instantly,
keeps on-device bullet lists properly separated, and tidies several buttons.
Existing settings, history, dictionary, snippets and downloaded models are kept.

## Dictionary

- Words you add are now applied more reliably. When you correct a word after
  dictating and choose Yes to add it, Onyx also remembers what it misheard (for
  example "Klein" for Cline) and now fixes it every time, with every speech engine
  and every cleanup option, including on-device cleanup and with AI cleanup off.
  Previously this only helped when Groq or Gemini cleanup was on.
- Fixes are careful: whole words only, never inside file names, paths, email
  addresses or identifiers, and everyday words that need context (such as "cloud")
  are left to AI cleanup. A word that is also a common surname is only changed where
  it is written as a name in the middle of a sentence.
- The Dictionary is simpler: type a word and add it. The optional "Also heard as"
  field has been removed; what Onyx has learned is kept automatically, including
  when you edit a word.
- Enabled, Edit and Delete in each row are now small, matching buttons.

## Snippets

- Delete is now a quiet text button that turns red on hover, matching the rest of
  the app, instead of a bright red label.
- The settings column now reads "Any case" or "Exact case", with an explanation on
  hover, instead of "Fuzzy Case" and "Case Match".
- Delete buttons for app context rules on the AI page use the same style.

## AI cleanup

- On-device cleanup no longer folds a second point into the previous bullet. When a
  list item contains a sentence that clearly starts a new item, such as "A second
  thing...", "Another issue...", "One more thing..." or "Finally...", it becomes its
  own bullet. Words are never added, removed or reordered.

## History

- Recording waveforms now appear immediately when you open a dictation. Onyx keeps a
  small waveform outline beside each recording instead of loading and processing the
  whole recording first, and prepares it while you hover over a dictation. The audio
  itself still loads only when you press Play.
- Waveform outlines are removed together with their recordings.

## Appearance

- Switching between Dark and Light no longer flashes the window. The glass
  background is no longer rebuilt on every theme change, and the page changes colour
  together with the window instead of a moment before it.
- The update notice sits above the page content instead of over the Onyx logo, with
  more space below it. Update and Later are now the same compact size, with centred
  labels of the same style.

## Notes

- The installer is not Authenticode-signed, so Windows SmartScreen may show a warning.
  Choose More info, then Run anyway. Updates from inside Onyx are signed and verified.
