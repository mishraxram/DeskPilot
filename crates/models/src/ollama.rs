//! Ollama local model provider.

use anyhow::{Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::provider::{Message, ModelAbilities, ModelProvider, ProviderConfig, Response};

/// Ollama API request.
#[derive(Debug, Serialize)]
struct OllamaRequest {
    model: String,
    messages: Vec<OllamaMessage>,
    stream: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct OllamaMessage {
    role: String,
    content: String,
}

/// Ollama API response.
#[derive(Debug, Deserialize)]
struct OllamaResponse {
    message: OllamaMessage,
    eval_count: Option<u32>,
    prompt_eval_count: Option<u32>,
}

/// Ollama provider for local models.
pub struct OllamaProvider {
    config: ProviderConfig,
    client: reqwest::Client,
    base_url: String,
}

impl OllamaProvider {
    /// Create a new Ollama provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let base_url = config
            .base_url
            .clone()
            .unwrap_or_else(|| "http://localhost:11434".into());

        Ok(Self {
            config,
            client: reqwest::Client::new(),
            base_url,
        })
    }
}

#[async_trait]
impl ModelProvider for OllamaProvider {
    fn name(&self) -> &str {
        "ollama"
    }

    fn model(&self) -> &str {
        &self.config.model
    }

    fn abilities(&self) -> ModelAbilities {
        ModelAbilities {
            images: false,          // Depends on model
            tool_calls: false,      // Depends on model
            context_tokens: 8_192,  // Typical for llama models
            cost_per_1k_input: 0.0, // Free (local)
            cost_per_1k_output: 0.0,
        }
    }

    async fn complete(&self, messages: &[Message]) -> Result<Response> {
        let request = OllamaRequest {
            model: self.config.model.clone(),
            messages: messages
                .iter()
                .map(|m| OllamaMessage {
                    role: m.role.clone(),
                    content: m.content.clone(),
                })
                .collect(),
            stream: false,
        };

        let response = self
            .client
            .post(format!("{}/api/chat", self.base_url))
            .json(&request)
            .send()
            .await
            .context("Ollama API request failed")?;

        let response: OllamaResponse = response
            .json()
            .await
            .context("Failed to parse Ollama response")?;

        let tokens_used = response
            .eval_count
            .zip(response.prompt_eval_count)
            .map(|(eval, prompt)| eval + prompt)
            .unwrap_or(0);

        Ok(Response {
            text: response.message.content,
            tool_calls: vec![],
            tokens_used,
            cost_usd: 0.0, // Free (local)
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
