//! Voice input support using whisper-rs or cloud STT.

use anyhow::{Context, Result};
use async_trait::async_trait;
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
///
/// `#[async_trait]` keeps the method dyn compatible so callers can hold a
/// `Box<dyn SpeechToText>` without knowing the concrete provider.
#[async_trait]
pub trait SpeechToText: Send + Sync {
    /// Provider name: "whisper-local", "openai".
    fn name(&self) -> &'static str;

    /// Transcribe audio to text.
    async fn transcribe(&self, audio_data: &[u8]) -> Result<String>;
}

/// Local Whisper STT using whisper-rs.
pub struct WhisperLocal;

impl WhisperLocal {
    /// Create new local Whisper provider.
    pub fn new() -> Result<Self> {
        // TODO: load a whisper-rs model here.
        Ok(Self)
    }
}

impl Default for WhisperLocal {
    fn default() -> Self {
        Self
    }
}

#[async_trait]
impl SpeechToText for WhisperLocal {
    fn name(&self) -> &'static str {
        "whisper-local"
    }

    async fn transcribe(&self, _audio_data: &[u8]) -> Result<String> {
        // TODO: run whisper-rs over the samples.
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

    /// The API key this provider will send.
    pub fn api_key(&self) -> &str {
        &self.api_key
    }
}

#[async_trait]
impl SpeechToText for OpenAIWhisper {
    fn name(&self) -> &'static str {
        "openai"
    }

    async fn transcribe(&self, audio_data: &[u8]) -> Result<String> {
        let part = reqwest::multipart::Part::bytes(audio_data.to_vec())
            .file_name("audio.wav")
            .mime_str("audio/wav")
            .context("audio part")?;
        let form = reqwest::multipart::Form::new()
            .part("file", part)
            .text("model", "whisper-1");

        let response = self
            .client
            .post("https://api.openai.com/v1/audio/transcriptions")
            .bearer_auth(&self.api_key)
            .multipart(form)
            .send()
            .await
            .context("OpenAI Whisper request failed")?;

        let status = response.status();
        let body: serde_json::Value = response
            .json()
            .await
            .context("Failed to parse OpenAI Whisper response")?;
        if !status.is_success() {
            anyhow::bail!("OpenAI Whisper API error {status}: {body}");
        }
        Ok(body["text"].as_str().unwrap_or_default().to_owned())
    }
}

/// Create an STT provider from config.
///
/// Falls back to the local provider for an unknown name.
pub fn create_stt(config: &VoiceConfig) -> Result<Box<dyn SpeechToText>> {
    match config.stt_provider.as_str() {
        "whisper-local" => Ok(Box::new(WhisperLocal::new()?)),
        "openai" => {
            let api_key = std::env::var("OPENAI_API_KEY").unwrap_or_else(|_| "missing".into());
            Ok(Box::new(OpenAIWhisper::new(api_key)))
        }
        "google" => Ok(Box::new(WhisperLocal::new()?)),
        _ => Ok(Box::new(WhisperLocal::new()?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_voice_config_is_off_and_local() {
        let config = VoiceConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.stt_provider, "whisper-local");
        assert_eq!(config.push_to_talk_key, "Space");
    }

    #[tokio::test]
    async fn create_stt_returns_a_provider_for_known_names() {
        for provider in ["whisper-local", "openai", "google", "unknown"] {
            let config = VoiceConfig {
                enabled: true,
                stt_provider: provider.into(),
                push_to_talk_key: "Space".into(),
            };
            let stt = create_stt(&config).expect("provider");
            assert_eq!(stt.name(), provider_name(&config.stt_provider));
        }
    }

    #[tokio::test]
    async fn the_openai_provider_keeps_its_name() {
        // No network call and no env writes: `create_stt` builds the provider
        // from the config alone, and the name must not leak the API key.
        let config = VoiceConfig {
            enabled: true,
            stt_provider: "openai".into(),
            push_to_talk_key: "Space".into(),
        };
        let stt = create_stt(&config).expect("provider");
        assert_eq!(stt.name(), "openai");
    }

    /// The name `create_stt` should give for each configured provider.
    fn provider_name(configured: &str) -> &'static str {
        match configured {
            "openai" => "openai",
            _ => "whisper-local",
        }
    }
}
