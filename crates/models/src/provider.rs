//! Core model provider trait and configuration types.

use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// What a model can do.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelAbilities {
    /// Can accept images in prompts.
    pub images: bool,
    /// Can make tool calls (function calling).
    pub tool_calls: bool,
    /// Context window in tokens.
    pub context_tokens: u32,
    /// Cost per 1K tokens in USD (input).
    pub cost_per_1k_input: f64,
    /// Cost per 1K tokens in USD (output).
    pub cost_per_1k_output: f64,
}

/// Configuration for a model provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Provider name: "anthropic", "openai", "gemini", "ollama".
    pub provider: String,
    /// Model name: "claude-3-5-sonnet-20241022", "gpt-4", etc.
    pub model: String,
    /// API key environment variable name (not the key itself).
    pub api_key_env: Option<String>,
    /// Base URL for OpenAI-compatible APIs (optional).
    pub base_url: Option<String>,
}

/// A message in a conversation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    /// Role: "user", "assistant", "system".
    pub role: String,
    /// Text content.
    pub content: String,
}

/// A response from a model.
#[derive(Debug, Clone)]
pub struct Response {
    /// The model's text response.
    pub text: String,
    /// Tool calls the model wants to make (if any).
    pub tool_calls: Vec<ToolCall>,
    /// Tokens used (input + output).
    pub tokens_used: u32,
    /// Cost in USD.
    pub cost_usd: f64,
}

/// A tool call requested by the model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    /// Tool name.
    pub name: String,
    /// Arguments as JSON.
    pub arguments: serde_json::Value,
}

/// Trait for model providers (Anthropic, OpenAI, Gemini, Ollama, etc.).
#[async_trait]
pub trait ModelProvider: Send + Sync {
    /// Provider name.
    fn name(&self) -> &str;

    /// Model name within the provider, such as `claude-3-5-sonnet-20241022`.
    fn model(&self) -> &str;

    /// What this model can do.
    fn abilities(&self) -> ModelAbilities;

    /// Send a prompt and get a response.
    async fn complete(&self, messages: &[Message]) -> Result<Response>;

    /// Test connectivity (ping the API).
    async fn ping(&self) -> Result<()>;
}

/// Build a provider from a role's configuration.
///
/// Falls back to the OpenAI-compatible adapter for an unknown provider name,
/// so a typo in `deskpilot.toml` still talks to an OpenAI-shaped API.
pub fn create_provider(config: &ProviderConfig) -> Result<Box<dyn ModelProvider>> {
    let provider: Box<dyn ModelProvider> = match config.provider.as_str() {
        "anthropic" => Box::new(crate::anthropic::AnthropicProvider::new(config.clone())?),
        "openai" => Box::new(crate::openai_compat::OpenAICompatProvider::new(
            config.clone(),
        )?),
        "gemini" => Box::new(crate::gemini::GeminiProvider::new(config.clone())?),
        "ollama" => Box::new(crate::ollama::OllamaProvider::new(config.clone())?),
        _ => Box::new(crate::openai_compat::OpenAICompatProvider::new(
            config.clone(),
        )?),
    };
    Ok(provider)
}
