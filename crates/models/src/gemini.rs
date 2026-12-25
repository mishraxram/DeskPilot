//! Google Gemini model provider.

use anyhow::{Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::provider::{Message, ModelAbilities, ModelProvider, ProviderConfig, Response};

/// Gemini API request.
#[derive(Debug, Serialize)]
struct GeminiRequest {
    contents: Vec<GeminiContent>,
}

#[derive(Debug, Serialize)]
struct GeminiContent {
    parts: Vec<GeminiPart>,
    role: String,
}

#[derive(Debug, Serialize)]
struct GeminiPart {
    text: String,
}

/// Gemini API response.
#[derive(Debug, Deserialize)]
struct GeminiResponse {
    candidates: Vec<GeminiCandidate>,
    usage_metadata: Option<GeminiUsage>,
}

#[derive(Debug, Deserialize)]
struct GeminiCandidate {
    content: GeminiContentResponse,
}

#[derive(Debug, Deserialize)]
struct GeminiContentResponse {
    parts: Vec<GeminiPartResponse>,
}

#[derive(Debug, Deserialize)]
struct GeminiPartResponse {
    text: String,
}

#[derive(Debug, Deserialize)]
struct GeminiUsage {
    prompt_token_count: u32,
    candidates_token_count: u32,
}

/// Gemini provider.
pub struct GeminiProvider {
    config: ProviderConfig,
    client: reqwest::Client,
    api_key: String,
}

impl GeminiProvider {
    /// Create a new Gemini provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key_env = config.api_key_env.as_deref().unwrap_or("GEMINI_API_KEY");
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
impl ModelProvider for GeminiProvider {
    fn name(&self) -> &str {
        "gemini"
    }

    fn model(&self) -> &str {
        &self.config.model
    }

    fn abilities(&self) -> ModelAbilities {
        ModelAbilities {
            images: true,
            tool_calls: true,
            context_tokens: 1_000_000,  // Gemini Pro
            cost_per_1k_input: 0.0005,  // $0.50 per 1M tokens
            cost_per_1k_output: 0.0015, // $1.50 per 1M tokens
        }
    }

    async fn complete(&self, messages: &[Message]) -> Result<Response> {
        let request = GeminiRequest {
            contents: messages
                .iter()
                .map(|m| GeminiContent {
                    parts: vec![GeminiPart {
                        text: m.content.clone(),
                    }],
                    role: if m.role == "assistant" {
                        "model"
                    } else {
                        "user"
                    }
                    .into(),
                })
                .collect(),
        };

        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            self.config.model, self.api_key
        );

        let response = self
            .client
            .post(&url)
            .json(&request)
            .send()
            .await
            .context("Gemini API request failed")?;

        let response: GeminiResponse = response
            .json()
            .await
            .context("Failed to parse Gemini response")?;

        let text = response
            .candidates
            .first()
            .and_then(|c| c.content.parts.first())
            .map(|p| p.text.clone())
            .unwrap_or_default();

        let tokens_used = response
            .usage_metadata
            .map(|u| u.prompt_token_count + u.candidates_token_count)
            .unwrap_or(0);

        let cost_usd = (tokens_used as f64 / 1000.0) * 0.001; // Rough estimate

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
