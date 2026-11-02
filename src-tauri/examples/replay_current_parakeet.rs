//! Read-only local replay of a prepared WAV. Does not paste, upload or alter settings.
use std::{path::PathBuf, time::Instant};

#[tokio::main]
async fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let variant = args.next().ok_or("Expected variant and prepared WAV path")?.into_string().map_err(|_| "Invalid variant")?;
    if !["unified-en", "v3-gguf", "cohere"].contains(&variant.as_str()) { return Err("Unknown current local model".into()); }
    let audio = PathBuf::from(args.next().ok_or("Missing prepared WAV")?);
    let dictionary = match args.next() { Some(flag) if flag == "--dictionary" => true, Some(_) => return Err("Expected --dictionary".into()), None => false };
    if args.next().is_some() { return Err("Unexpected argument".into()); }
    let root = dirs::config_dir().ok_or("Missing app data directory")?.join("com.typr.app");
    let model = root.join(if variant == "cohere" { typr_lib::transcribe_cohere::model_dir_name("") }
        else { typr_lib::transcribe_parakeet::model_dir_name(&variant) });
    let terms = if dictionary {
        serde_json::from_str::<typr_lib::dictionary::Dictionary>(&std::fs::read_to_string(root.join("dictionary.json")).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?.recognition_terms()
    } else { Vec::new() };
    let started = Instant::now();
    typr_lib::gguf_asr::prewarm(&model)?;
    println!("MODEL_LOAD_MS={}", started.elapsed().as_millis());
    let started = Instant::now();
    let text = typr_lib::gguf_asr::transcribe_with_vocabulary(&model, &audio, &terms).await?;
    println!("DECODE_MS={} TEXT={text}", started.elapsed().as_millis());
    typr_lib::transcribe_parakeet::release_model();
    Ok(())
}
