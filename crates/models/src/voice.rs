//! Voice input support using whisper-rs or cloud STT.

use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Voice input configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceConfig {
    /// Enable voice input.
    pub enabled: bool,
    /// STT provider: "whisper-local", "openai", "google".
    pub stt_provider: String,
    /// Push-to-talk key (e.g., "Space", "Ctrl").
    pub push_to_talk_key: String,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            stt_provider: "whisper-local".into(),
            push_to_talk_key: "Space".into(),
        }
    }
}

/// Speech-to-text provider trait.
pub trait SpeechToText: Send + Sync {
    /// Transcribe audio to text.
    async fn transcribe(&self, audio_data: &[u8]) -> Result<String>;
}

/// Local Whisper STT using whisper-rs.
pub struct WhisperLocal {
    // whisper-rs model would go here
}

impl WhisperLocal {
    /// Create new local Whisper provider.
    pub fn new() -> Result<Self> {
        // TODO: Initialize whisper-rs model
        Ok(Self {})
    }
}

impl SpeechToText for WhisperLocal {
    async fn transcribe(&self, _audio_data: &[u8]) -> Result<String> {
        // TODO: Use whisper-rs to transcribe
        Ok("transcribed text".into())
    }
}

/// OpenAI Whisper API STT.
pub struct OpenAIWhisper {
    api_key: String,
    client: reqwest::Client,
}

impl OpenAIWhisper {
    /// Create new OpenAI Whisper provider.
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
        }
    }
}

impl SpeechToText for OpenAIWhisper {
    async fn transcribe(&self, _audio_data: &[u8]) -> Result<String> {
        // TODO: Call OpenAI Whisper API
        Ok("transcribed text".into())
    }
}

/// Create STT provider from config.
pub fn create_stt(config: &VoiceConfig) -> Result<Box<dyn SpeechToText>> {
    match config.stt_provider.as_str() {
        "whisper-local" => Ok(Box::new(WhisperLocal::new()?)),
        "openai" => {
            let api_key = std::env::var("OPENAI_API_KEY")
                .unwrap_or_else(|_| "missing".into());
            Ok(Box::new(OpenAIWhisper::new(api_key)))
        }
        "google" => {
            // TODO: Google Speech-to-Text
            Ok(Box::new(WhisperLocal::new()?))
        }
        _ => Ok(Box::new(WhisperLocal::new()?)),
    }
}
