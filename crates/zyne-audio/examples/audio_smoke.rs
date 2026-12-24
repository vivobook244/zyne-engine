//! Physical-device smoke test for the initial Kira desktop audio backend.
//!
//! Run with: cargo run -p zyne-audio --example audio_smoke

use std::{
    error::Error,
    f64::consts::TAU,
    fs::{self, File},
    io::Write,
    path::Path,
    thread,
    time::Duration,
};

use zyne_audio::{AudioClip, AudioEngine, AudioEngineConfig};

const SAMPLE_RATE: u32 = 44_100;
const FREQUENCY_HZ: f64 = 440.0;
const DURATION_SECONDS: u32 = 4;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::temp_dir().join(format!(
        "zyne-audio-smoke-{}.wav",
        std::process::id()
    ));

    write_test_wave(&path)?;
    let playback_result = run_playback_smoke(&path);
    let cleanup_result = fs::remove_file(&path);

    playback_result?;
    cleanup_result?;
    println!("Audio smoke test completed and temporary WAV was removed.");
    Ok(())
}

fn run_playback_smoke(path: &Path) -> Result<(), Box<dyn Error>> {
    println!("Initializing the default desktop audio output...");
    let mut engine = AudioEngine::new(AudioEngineConfig::default())?;
    engine.set_master_volume(0.7)?;

    println!("Decoding the generated 440 Hz WAV clip...");
    let clip = AudioClip::from_file(path)?;

    println!("Playing. You should hear a steady tone.");
    let voice = engine.play(&clip)?;
    thread::sleep(Duration::from_millis(450));

    println!("Pausing playback...");
    engine.pause(voice)?;
    thread::sleep(Duration::from_millis(350));

    println!("Resuming playback...");
    engine.resume(voice)?;
    thread::sleep(Duration::from_millis(450));

    println!("Reducing this voice to 35% volume...");
    engine.set_voice_volume(voice, 0.35)?;
    thread::sleep(Duration::from_millis(500));

    println!("Stopping playback...");
    engine.stop(voice)?;
    thread::sleep(Duration::from_millis(350));
    engine.reap_finished_voices();

    println!(
        "Playback sequence finished. Active voices retained: {}",
        engine.active_voice_count()
    );
    Ok(())
}

fn write_test_wave(path: &Path) -> Result<(), Box<dyn Error>> {
    let sample_count = SAMPLE_RATE * DURATION_SECONDS;
    let data_size = sample_count * 2;
    let mut file = File::create(path)?;

    file.write_all(b"RIFF")?;
    file.write_all(&(36_u32 + data_size).to_le_bytes())?;
    file.write_all(b"WAVE")?;
    file.write_all(b"fmt ")?;
    file.write_all(&16_u32.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&SAMPLE_RATE.to_le_bytes())?;
    file.write_all(&(SAMPLE_RATE * 2).to_le_bytes())?;
    file.write_all(&2_u16.to_le_bytes())?;
    file.write_all(&16_u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_size.to_le_bytes())?;

    for index in 0..sample_count {
        let phase = TAU * FREQUENCY_HZ * f64::from(index) / f64::from(SAMPLE_RATE);
        #[allow(clippy::cast_possible_truncation)]
        let sample = (phase.sin() * f64::from(i16::MAX) * 0.35) as i16;
        file.write_all(&sample.to_le_bytes())?;
    }

    file.flush()?;
    Ok(())
}
