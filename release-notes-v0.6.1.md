# Onyx 0.6.1

This update brings back the notice at the top of the window that tells you a new
version of Onyx is available, and makes Onyx look for new versions while it is
running in the tray, not only when it starts. Existing settings, history,
dictionary, snippets and downloaded models are kept.

## Update notice

- The "Onyx x.y.z is available" notice with Update and Later buttons appears at
  the top of the window again, on Home and every other page. For several
  versions it never appeared, and a new version was only visible on the
  Settings page. The notice is still hidden while the Updates section in
  Settings is open, where the same information is already shown.
- Onyx usually stays in the tray for days, and it used to check for a new
  version only when it started. It now also checks when you open the window,
  at most once every four hours, so a new release shows up without restarting.
- The notice no longer reappears while an update is downloading.
- Choosing Later still hides the notice until the next release.

## Updating from 0.6.0

- Onyx 0.6.0 has the old behaviour, so it will not show the notice for this
  release. Open Settings, then General, and choose Check for updates to install
  0.6.1. From 0.6.1 on, new versions are announced at the top of the window.

## Notes

- The installer is not Authenticode-signed, so Windows SmartScreen may show a
  warning. Choose More info, then Run anyway. Updates from inside Onyx are
  signed and verified.
