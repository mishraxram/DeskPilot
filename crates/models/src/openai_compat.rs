//! OpenAI-compatible model provider (works with OpenAI, DeepSeek, OpenRouter, Groq, LM Studio, vLLM).

use anyhow::{Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::provider::{Message, ModelAbilities, ModelProvider, ProviderConfig, Response};

/// OpenAI API request.
#[derive(Debug, Serialize)]
struct OpenAIRequest {
    model: String,
    messages: Vec<OpenAIMessage>,
    max_tokens: u32,
}

#[derive(Debug, Serialize, Deserialize)]
struct OpenAIMessage {
    role: String,
    #[serde(default)]
    content: Option<String>,
}

/// OpenAI API response.
#[derive(Debug, Deserialize)]
struct OpenAIResponse {
    choices: Vec<OpenAIChoice>,
    usage: Option<OpenAIUsage>,
}

#[derive(Debug, Deserialize)]
struct OpenAIChoice {
    message: OpenAIMessage,
}

#[derive(Debug, Deserialize)]
struct OpenAIUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
}

/// OpenAI-compatible provider.
pub struct OpenAICompatProvider {
    config: ProviderConfig,
    client: reqwest::Client,
    api_key: String,
    base_url: String,
}

impl OpenAICompatProvider {
    /// Create a new OpenAI-compatible provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key_env = config.api_key_env.as_deref().unwrap_or("OPENAI_API_KEY");
        let api_key =
            std::env::var(api_key_env).context(format!("Missing API key: {api_key_env}"))?;

        let base_url = config
            .base_url
            .clone()
            .unwrap_or_else(|| "https://api.openai.com/v1".into());

        Ok(Self {
            config,
            client: reqwest::Client::new(),
            api_key,
            base_url,
        })
    }
}

#[async_trait]
impl ModelProvider for OpenAICompatProvider {
    fn name(&self) -> &str {
        "openai"
    }

    fn model(&self) -> &str {
        &self.config.model
    }

    fn abilities(&self) -> ModelAbilities {
        ModelAbilities {
            images: true, // GPT-4 Vision
            tool_calls: true,
            context_tokens: 128_000,  // GPT-4
            cost_per_1k_input: 0.01,  // $10 per 1M tokens
            cost_per_1k_output: 0.03, // $30 per 1M tokens
        }
    }

    async fn complete(&self, messages: &[Message]) -> Result<Response> {
        let request = OpenAIRequest {
            model: self.config.model.clone(),
            messages: messages
                .iter()
                .map(|m| OpenAIMessage {
                    role: m.role.clone(),
                    content: Some(m.content.clone()),
                })
                .collect(),
            max_tokens: 4096,
        };

        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&request)
            .send()
            .await
            .context("OpenAI API request failed")?;

        let response: OpenAIResponse = response
            .json()
            .await
            .context("Failed to parse OpenAI response")?;

        let text = response
            .choices
            .first()
            .and_then(|c| c.message.content.clone())
            .unwrap_or_default();

        let tokens_used = response
            .usage
            .map(|u| u.prompt_tokens + u.completion_tokens)
            .unwrap_or(0);

        let cost_usd = (tokens_used as f64 / 1000.0) * 0.02; // Rough estimate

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
