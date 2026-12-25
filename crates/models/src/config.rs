//! Configuration file support for DeskPilot.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::provider::ProviderConfig;
use crate::voice::VoiceConfig;

/// Main configuration file structure (deskpilot.toml).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeskPilotConfig {
    /// Model configurations per role.
    pub models: ModelsConfig,
    /// Voice input configuration.
    pub voice: VoiceConfig,
    /// Apps to black out before screenshots.
    pub blackout_apps: Vec<String>,
    /// Audit log location.
    pub audit: String,
    /// Default approval timeout in seconds.
    pub timeout_secs: u64,
}

/// Model configurations for different roles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelsConfig {
    /// Planner model (complex reasoning).
    pub planner: ProviderConfig,
    /// Routine model (simple tasks).
    pub routine: ProviderConfig,
    /// Safety checker model.
    pub safety: ProviderConfig,
}

impl Default for DeskPilotConfig {
    fn default() -> Self {
        Self {
            models: ModelsConfig {
                planner: ProviderConfig {
                    provider: "anthropic".into(),
                    model: "claude-3-5-sonnet-20241022".into(),
                    api_key_env: Some("ANTHROPIC_API_KEY".into()),
                    base_url: None,
                },
                routine: ProviderConfig {
                    provider: "openai".into(),
                    model: "gpt-4o-mini".into(),
                    api_key_env: Some("OPENAI_API_KEY".into()),
                    base_url: None,
                },
                safety: ProviderConfig {
                    provider: "openai".into(),
                    model: "gpt-4o-mini".into(),
                    api_key_env: Some("OPENAI_API_KEY".into()),
                    base_url: None,
                },
            },
            voice: VoiceConfig::default(),
            blackout_apps: vec!["1password".into(), "bitwarden".into(), "lastpass".into()],
            audit: "deskpilot-audit.jsonl".into(),
            timeout_secs: 60,
        }
    }
}

impl DeskPilotConfig {
    /// Load configuration from deskpilot.toml.
    pub fn load(path: &str) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: DeskPilotConfig = toml::from_str(&content)?;
        Ok(config)
    }

    /// Save configuration to deskpilot.toml.
    pub fn save(&self, path: &str) -> Result<()> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Create default configuration file.
    pub fn create_default(path: &str) -> Result<()> {
        let config = Self::default();
        config.save(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_config_loads() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/deskpilot-example.toml"
        );
        let config = DeskPilotConfig::load(path).expect("example config must load");
        assert_eq!(config.timeout_secs, 60);
        assert_eq!(
            config.blackout_apps,
            vec!["1password", "bitwarden", "lastpass"]
        );
        assert_eq!(config.models.planner.provider, "ollama");
        assert!(!config.voice.enabled);
    }
}
