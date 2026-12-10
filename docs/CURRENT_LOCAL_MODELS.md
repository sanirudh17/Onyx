# Current local speech models

This worktree adds GGUF inference with automatic Vulkan acceleration on Windows x64 and CPU fallback through transcribe-cpp 0.4.1. Model
weights are separate downloads, not installer resources. Existing settings and
old model files are not automatically deleted; their app selections and download routes are retired.

| Selection | Purpose | Download bytes |
| --- | --- | ---: |
| Parakeet Unified English Q8 | Current English-only architecture; supports native streaming upstream | 731,357,568 |
| Parakeet TDT v3 Q8 | Current multilingual TDT family, 25 languages | 739,508,576 |
| Cohere Transcribe 2.0 Q8 | Most accurate local recognition (2.1B), automatic acceleration | 2,352,361,856 |
| Cohere Transcribe 2.0 Nano Q8 | Smaller, ~3-4x faster Cohere 2 (456M) | 527,797,280 |
| Whisper Large v3 Turbo Q5 | Current Turbo family, lower memory quantization | 574,041,195 |
| Whisper Large v3 Turbo | Full precision Turbo conversion | 1,624,555,275 |
| Whisper Large v3 Q5 | Large v3 family, higher resource use | 1,081,140,203 |

Unified English uses native GPU streaming when available. TDT v3 and Cohere Transcribe 2 are offline models (transcribe.cpp lists streaming as unsupported for `cohere_v2`); Onyx decodes their completed speech chunks while the user is still talking, so only the final chunk remains at release. Cohere Transcribe 03-2026 is retired: its selection migrates to 2.0, and its 2.4 GB weights are removed only from Settings. CPU speed and accuracy depend on the
machine, microphone, language and recording. Newer architecture or conversion
does not guarantee every word will be more accurate.

Fresh installations default to Unified English for Parakeet and Large v3 Turbo
Q5 for Whisper. Existing Parakeet v3 selections migrate to GGUF v3; other retired
Parakeet selections migrate to Unified English. Unsupported Whisper choices
migrate to Turbo Q5. A migrated model still needs its separate verified download.
Nemotron is removed from the app. Existing weights are not silently deleted.
Whisper Turbo is substantially slower than Parakeet on this CPU; the latest
model family is not a promise of lower latency.

Parakeet uses Hex's MIT transcribe.cpp vocabulary fork, pinned at
`48a100638f108a5c65ebce08658fb05a08cdf000` (transcribe.cpp 0.6.0 + Cohere 2). Supported models receive a bounded,
ranked list of enabled dictionary spellings and snippet triggers. Aliases and
snippet payloads are excluded. Decoder hints compete with acoustic evidence;
they never impose unconditional text replacements. Cohere uses the same local
CPU adapter but does not receive unsupported vocabulary options.

For local dictation with AI off, background cloud model discovery is skipped.
Fonts ship locally and loopback inference clients bypass system proxies.
A real network-disconnected comparison remains a manual verification step.
AI cleanup, when enabled, still requires the network regardless of speech engine.

Downloads use immutable Hugging Face revisions and expected byte counts and
SHA-256 digests. A temporary file is promoted only after both checks pass. An
interrupted or corrupt download does not replace the installed artifact.

## Sources and licenses

- [Parakeet Unified English](https://huggingface.co/nvidia/parakeet-unified-en-0.6b):
  NVIDIA Open Model License. [Q8 conversion](https://huggingface.co/handy-computer/parakeet-unified-en-0.6b-gguf).
- [Parakeet TDT v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3): CC-BY-4.0,
  NVIDIA. [Q8 conversion](https://huggingface.co/handy-computer/parakeet-tdt-0.6b-v3-gguf).
- [OpenAI Whisper](https://github.com/openai/whisper): MIT.
  [Official whisper.cpp conversions](https://huggingface.co/ggerganov/whisper.cpp).
- [Cohere Transcribe 2.0](https://huggingface.co/CohereLabs/cohere-transcribe-2.0) and
  [2.0 Nano](https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano): Apache-2.0.
  [Q8 conversions](https://huggingface.co/handy-computer/cohere-transcribe-2.0-gguf).
- [Hex cleanup tagger v3.1](https://github.com/anomalyco/hex/releases/tag/model-cleanup-tagger-3):
  fine-tuned ModernBERT/Ettin encoder (Apache-2.0); runtime ported from Hex (MIT).
- [transcribe.cpp vocabulary fork](https://github.com/anomalyco/transcribe.cpp): MIT;
  Rust binding `transcribe-cpp` 0.6.0. Vulkan backend on Windows x64; CPU fallback remains available.
- [Hex](https://github.com/anomalyco/hex): MIT. Its model catalog and session
  lifecycle informed this integration; Onyx's adapter is original code.

Whisper.cpp v1.9.5's release notes point to Windows binary build **b5454**,
already used by Onyx. The release has no separate Windows binary assets.
Keeping its matching executable/DLL set avoids mixing incompatible runtimes.
This model update does not claim that the runtime was upgraded when it was
already the current published Windows build.

## Development checks

The native dependency needs CMake, the Visual Studio C++ toolchain and the Vulkan SDK on Windows x64. The SDK is a development dependency and is not bundled with Typr. The pinned 1.73 MB Vulkan loader is bundled so a system without a usable GPU can start and use CPU. Prepare it with `powershell -File scripts/prepare-vulkan-runtime.ps1`; set `VULKAN_SDK` to the installed SDK root before building. On
this machine, CMake is available in Visual Studio Build Tools:

```powershell
$env:CMAKE = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
$env:CARGO_TARGET_DIR = 'C:\Users\sanir\Typr\src-tauri\target'
$env:VULKAN_SDK = 'C:\VulkanSDK\1.4.363.0' # use your actual SDK path
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --lib --manifest-path src-tauri/Cargo.toml
```

Read-only replay accepts a prepared mono 16 kHz PCM16 WAV and never pastes,
uploads or changes settings:

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --example replay_current_parakeet -- unified-en C:\path\prepared.wav
cargo run --manifest-path src-tauri/Cargo.toml --example replay_current_parakeet -- v3-gguf C:\path\prepared.wav --dictionary
cargo run --manifest-path src-tauri/Cargo.toml --example replay_current_parakeet -- cohere C:\path\prepared.wav
```

No release build, merge or publication is authorized for this worktree yet.

## Verification limits

The current unit suite passed 493 tests (six ignored). Retained quiet speech
replayed correctly through both current Parakeet choices and Cohere. A synthetic
phrase improved from ?Tori? to the enabled dictionary spelling ?Tauri? with native
Parakeet vocabulary enabled. Longer retained speech still contains recognition
errors; these checks do not establish universal accuracy. No cloud audio upload was performed. CPU figures above predate the Vulkan update; accelerated replay results are recorded in the worktree review.

## Automatic acceleration

Windows x64 uses the same Vulkan backend and automatic device selection as Hex. GPU dispatch uses one CPU thread; CPU fallback uses the runtime default. Initial GPU preparation warms 1.5, 8 and 25 second synthetic inputs plus an 8 second streaming probe where supported; none is saved or pasted. Ready is deferred until preparation completes. GPU models expire after ten idle minutes, CPU models after three; unrelated settings changes retain the shared cache. A GPU decode failure retries the complete recording on CPU and keeps that CPU model cached. Only F32, F16 and Q8 shaders needed by the pinned current models are embedded. Whisper acceleration remains its separate optional download. No Fluid Mini model is integrated.
