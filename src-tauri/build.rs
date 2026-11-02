fn main() {
    // The statically linked Vulkan backend imports the small Khronos loader.
    // Stage it beside dev/test executables too: a PC without a graphics driver
    // must still start and let Backend::Auto select CPU. Never bundle a driver
    // or the development SDK. Release resources install this same DLL at root.
    if std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-msvc") {
        println!("cargo:rerun-if-env-changed=VULKAN_SDK");
        let sdk = std::path::PathBuf::from(std::env::var_os("VULKAN_SDK").expect("Set VULKAN_SDK to the installed Vulkan SDK directory"));
        // The native static link manifest names vulkan-1.lib; carry the SDK's
        // import-library search path into the final Rust link as well.
        println!("cargo:rustc-link-search=native={}", sdk.join("Lib").display());
        let source = std::path::Path::new("binaries/vulkan/vulkan-1.dll");
        println!("cargo:rerun-if-changed={}", source.display());
        let bytes = std::fs::read(source).expect("Run powershell -File scripts/prepare-vulkan-runtime.ps1 from the repository root before building Windows x64");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let profile = out.ancestors().nth(3).expect("Cargo profile directory");
        for directory in [profile.to_path_buf(), profile.join("deps"), profile.join("examples")] {
            std::fs::create_dir_all(&directory).expect("Create native runtime directory");
            let target = directory.join("vulkan-1.dll");
            if std::fs::read(&target).ok().as_deref() != Some(bytes.as_slice()) {
                std::fs::write(&target, &bytes).expect("Stage Vulkan loader beside executable");
            }
        }
    }
    tauri_build::build()
}
