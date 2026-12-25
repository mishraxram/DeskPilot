//! Anthropic Claude model provider.

use anyhow::{Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::provider::{Message, ModelAbilities, ModelProvider, ProviderConfig, Response};

/// Anthropic API request.
#[derive(Debug, Serialize)]
struct AnthropicRequest {
    model: String,
    max_tokens: u32,
    messages: Vec<AnthropicMessage>,
}

#[derive(Debug, Serialize)]
struct AnthropicMessage {
    role: String,
    content: String,
}

/// Anthropic API response.
#[derive(Debug, Deserialize)]
struct AnthropicResponse {
    content: Vec<AnthropicContent>,
    usage: AnthropicUsage,
}

#[derive(Debug, Deserialize)]
struct AnthropicContent {
    _type: String,
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AnthropicUsage {
    input_tokens: u32,
    output_tokens: u32,
}

/// Anthropic provider implementation.
pub struct AnthropicProvider {
    config: ProviderConfig,
    client: reqwest::Client,
    api_key: String,
}

impl AnthropicProvider {
    /// Create a new Anthropic provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key_env = config.api_key_env.as_deref().unwrap_or("ANTHROPIC_API_KEY");
        let api_key =
            std::env::var(api_key_env).context(format!("Missing API key: {api_key_env}"))?;

        Ok(Self {
            config,
            client: reqwest::Client::new(),
            api_key,
        })
    }
}

#[async_trait]
impl ModelProvider for AnthropicProvider {
    fn name(&self) -> &str {
        "anthropic"
    }

    fn model(&self) -> &str {
        &self.config.model
    }

    fn abilities(&self) -> ModelAbilities {
        ModelAbilities {
            images: true, // Claude 3 supports images
            tool_calls: true,
            context_tokens: 200_000,   // Claude 3.5 Sonnet
            cost_per_1k_input: 0.003,  // $3 per 1M tokens
            cost_per_1k_output: 0.015, // $15 per 1M tokens
        }
    }

    async fn complete(&self, messages: &[Message]) -> Result<Response> {
        let request = AnthropicRequest {
            model: self.config.model.clone(),
            max_tokens: 4096,
            messages: messages
                .iter()
                .map(|m| AnthropicMessage {
                    role: m.role.clone(),
                    content: m.content.clone(),
                })
                .collect(),
        };

        let response = self
            .client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&request)
            .send()
            .await
            .context("Anthropic API request failed")?;

        let response: AnthropicResponse = response
            .json()
            .await
            .context("Failed to parse Anthropic response")?;

        let text = response
            .content
            .iter()
            .filter_map(|c| c.text.as_ref())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");

        let tokens_used = response.usage.input_tokens + response.usage.output_tokens;
        let cost_usd = (tokens_used as f64 / 1000.0) * 0.01; // Rough estimate

        Ok(Response {
            text,
            tool_calls: vec![], // TODO: Parse tool calls
            tokens_used,
            cost_usd,
        })
    }

    async fn ping(&self) -> Result<()> {
        let messages = vec![Message {
            role: "user".into(),
            content: "Ping".into(),
        }];
        self.complete(&messages).await?;
        Ok(())
    }
}
