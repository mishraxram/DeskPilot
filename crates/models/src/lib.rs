//! Model provider trait and adapters for LLM backends.
//!
//! Supports Anthropic, OpenAI-compatible, Gemini, and Ollama.

pub mod anthropic;
pub mod gemini;
pub mod ollama;
pub mod openai_compat;
pub mod provider;

pub use provider::{ModelAbilities, ModelProvider, ProviderConfig};