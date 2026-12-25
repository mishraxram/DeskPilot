//! Screen blackout for sensitive applications.

use serde::{Deserialize, Serialize};

/// Blackout configuration for sensitive apps.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlackoutConfig {
    /// Apps to black out before screenshots.
    pub apps: Vec<String>,
    /// Blackout style: "solid", "blur", "pixelate".
    pub style: BlackoutStyle,
}

/// How to black out sensitive areas.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum BlackoutStyle {
    /// Solid black rectangle.
    Solid,
    /// Gaussian blur.
    Blur,
    /// Pixelate the region.
    Pixelate,
}

impl Default for BlackoutConfig {
    fn default() -> Self {
        Self {
            apps: vec![
                "1password".into(),
                "bitwarden".into(),
                "lastpass".into(),
                "keeper".into(),
                "dashlane".into(),
            ],
            style: BlackoutStyle::Solid,
        }
    }
}

impl BlackoutConfig {
    /// Check if an app should be blacked out.
    pub fn should_blackout(&self, app_name: &str) -> bool {
        let name_lower = app_name.to_lowercase();
        self.apps
            .iter()
            .any(|app| name_lower.contains(&app.to_lowercase()))
    }

    /// Apply blackout to a screenshot region.
    /// TODO: Implement actual image processing.
    pub fn apply_blackout(&self, _image_data: &[u8], _region: (u32, u32, u32, u32)) -> Vec<u8> {
        // TODO: Implement blackout logic based on style
        _image_data.to_vec()
    }
}
