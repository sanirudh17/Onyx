# Onyx 0.4.1 validation

Application source and documentation were built from commit `0067998` on `main`.
The release tag also includes this validation report; no application inputs were
changed after the final build. Release input hashes were checked again after
packaging and runtime verification.

## Automated checks

- TypeScript checking and the Vite production build passed.
- Rust library tests: 507 passed, 6 ignored.
- JavaScript material, pill-theme and signing tests: 16 passed.
- Optimized Tauri Windows x64 build completed with NSIS and MSI bundles.
- The NSIS updater signature verifies against the configured public key.
- The updater manifest is BOM-free, targets version 0.4.1 and uses the renamed
  Onyx repository. Its embedded signature and release notes match local inputs.
- SHA-256 checksums match the installer, MSI, updater signature and manifest.
- Administrative MSI extraction succeeded. Packaged Vulkan runtime, CPU DLLs,
  speech sidecars and licenses match the pinned source files. Model weights and
  optional CUDA archives are not bundled.
- The extracted executable embeds the Onyx updater endpoint.

## Actual packaged application

The final MSI-extracted executable was launched from its packaged directory,
using the production `http://tauri.localhost/` application, not the Vite server.

- Reported version: 0.4.1; native material: glass.
- Parakeet Unified reported Vulkan acceleration on the NVIDIA GeForce RTX 4050
  Laptop GPU, streaming enabled, preparation complete and no GPU recovery state.
- Main-window and recording-pill light/dark cycling passed twice, including
  opposite operating-system theme notifications while an explicit theme was set.
- The first visible application frame contained existing statistics and history;
  no visible unhydrated application frame was observed.
- Sixty sampled cold-start frames had a peak white-pixel fraction of 0.000.
- A changed-background reopening check sampled 24 frames with a previous-backdrop
  fraction of 0.000.
- Native maximize and restore checks sampled two transitions with a maximum
  white-pixel fraction of 0.000. Contact sheets were visually inspected.
- An inactive-window fixture confirmed actual loss of focus while glass remained
  visible over a colored background (measured background color spread: 66).
  The resulting screenshot was visually inspected.

Private runtime screenshots contain user data and are intentionally not published.
These bounded samples cannot establish the absence of every intermittent Windows
compositor issue on other hardware or operating-system configurations.

## Scope and reproduction

The MSI was administratively extracted and its application launched; an installed
upgrade was not exercised. Signing here means Tauri updater signing, not Windows
Authenticode signing. Ignored Rust tests were not counted as passing. This release
validation does not establish universal Write Mode compatibility or new acoustic
accuracy benchmarks.

Local release verification after tagging:

```powershell
node scripts/verify-release.mjs 0.4.1
```

Published metadata, asset digests, release notes and latest-version verification:

```powershell
node scripts/verify-release.mjs 0.4.1 --remote --published
```

Public downloads must additionally be compared byte-for-byte by SHA-256 with the
locally verified artifacts before delivery is reported complete.
