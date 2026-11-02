//! Isolated-profile crash-marker check. Never changes the user's settings.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let executable = std::env::current_exe()?;
    let stamp = executable.metadata()?.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_nanos();
    let root = std::env::temp_dir().join(format!("typr-gpu-guard-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&root)?;
    let marker = root.join("gpu-start.pending");
    std::fs::write(&marker, format!("{}:{stamp}:7045d1c", env!("CARGO_PKG_VERSION")))?;
    typr_lib::gpu_guard::initialize(&root);
    assert!(typr_lib::gpu_guard::recovered());
    let model = dirs::config_dir().ok_or("No app data")?.join("com.typr.app")
        .join(typr_lib::transcribe_parakeet::model_dir_name("v3-gguf"));
    typr_lib::gguf_asr::prewarm(&model)?;
    let status = typr_lib::gguf_asr::device_status(&model.join("model.gguf")).ok_or("No device status")?;
    assert_eq!(status.backend, "cpu");
    assert!(!status.gpu);
    typr_lib::gpu_guard::clear_clean_exit();
    assert!(marker.exists(), "CPU recovery must survive a normal restart");
    std::fs::remove_file(marker)?;
    std::fs::remove_dir(root)?;
    println!("GPU_RECOVERY=PASS backend=cpu profile=isolated");
    Ok(())
}
