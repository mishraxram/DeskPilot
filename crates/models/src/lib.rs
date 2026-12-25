//! Model provider trait and adapters for LLM backends.
//!
//! Supports Anthropic, OpenAI-compatible, Gemini, and Ollama.

pub mod anthropic;
pub mod blackout;
pub mod config;
pub mod gemini;
pub mod ollama;
pub mod openai_compat;
pub mod provider;
pub mod voice;

pub use blackout::BlackoutConfig;
pub use config::DeskPilotConfig;
pub use provider::{
    Message, ModelAbilities, ModelProvider, ProviderConfig, Response, create_provider,
};
pub use voice::VoiceConfig;
