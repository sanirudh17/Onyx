//! Local preparation/switch timing; no microphone, cloud or settings changes.
use std::time::Instant;
#[tokio::main]
async fn main() -> Result<(), String> {
    let root = dirs::config_dir().ok_or("No app directory")?.join("com.typr.app");
    let cohere = root.join(typr_lib::transcribe_cohere::model_dir_name("03_2026"));
    let variant = std::env::args().nth(2).unwrap_or_else(|| "unified-en".into());
    let parakeet = root.join(typr_lib::transcribe_parakeet::model_dir_name(&variant));
    let audio = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let mut previous = std::collections::HashMap::new();
    for (name, directory) in [("cohere-first", &cohere), ("parakeet-first", &parakeet),
        ("cohere-return", &cohere), ("parakeet-return", &parakeet)] {
        let start = Instant::now();
        typr_lib::gguf_asr::prewarm(directory)?;
        let device = typr_lib::gguf_asr::device_status(&directory.join("model.gguf")).ok_or("No device")?;
        println!("SWITCH name={name} elapsed_ms={} gpu={} device={}", start.elapsed().as_millis(), device.gpu, device.name);
        for gpu in transcribe_cpp::devices().into_iter().filter(|d| d.device_type == transcribe_cpp::DeviceType::Gpu) {
            println!("GPU_BUDGET total={} free={}", gpu.memory_total, gpu.memory_free);
        }
        if let Some(audio) = &audio {
            let recognition = Instant::now();
            let text = typr_lib::gguf_asr::transcribe(directory, audio).await?;
            println!("RECOGNITION name={name} elapsed_ms={}", recognition.elapsed().as_millis());
            if let Some(first) = previous.insert(directory.clone(), text.clone()) { assert_eq!(first, text); }
            println!("REPLAY name={name} text={text}");
        }
    }
    typr_lib::gguf_asr::prewarm(&cohere)?;
    typr_lib::gguf_asr::leave_for_other_engine(true);
    typr_lib::model_cache::reap("local");
    let start = Instant::now();
    typr_lib::gguf_asr::prewarm(&cohere)?;
    println!("CPU_WHISPER_CACHE_RETURN_MS={}", start.elapsed().as_millis());
    if let Some(audio) = &audio {
        let text = typr_lib::gguf_asr::transcribe(&cohere, audio).await?;
        assert_eq!(previous.get(&cohere), Some(&text));
        println!("CPU_WHISPER_CACHE_TEXT=PASS");
    }
    typr_lib::gguf_asr::release();
    assert!(typr_lib::gguf_asr::device_status(&cohere.join("model.gguf")).is_none());
    assert!(typr_lib::gguf_asr::device_status(&parakeet.join("model.gguf")).is_none());
    println!("CACHE_RELEASE=PASS");
    Ok(())
}
