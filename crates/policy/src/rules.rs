//! Words the user marks as high impact for one app.

/// Per-app words that raise an action to `HighImpact`.
///
/// Only the user's daemon flags build this; models and MCP clients cannot.
/// A word matches anywhere in the target element's name, ignoring case.
/// Rules only raise risk, never lower it.
#[derive(Debug, Clone, Default)]
pub struct RiskRules {
    apps: Vec<(String, Vec<String>)>,
}

impl RiskRules {
    /// Add a word or phrase for `app`. Case and a trailing `.exe` are ignored
    /// on the app name; blank apps or words are ignored.
    pub fn add(&mut self, app: &str, word: &str) {
        let app = plain(app);
        let word = word.trim().to_lowercase();
        if app.is_empty() || word.is_empty() {
            return;
        }
        match self.apps.iter_mut().find(|(name, _)| *name == app) {
            Some((_, words)) => {
                if !words.contains(&word) {
                    words.push(word);
                }
            }
            None => self.apps.push((app, vec![word])),
        }
    }

    /// True when a word for `app` appears in the target `name`.
    pub(crate) fn raises(&self, app: &str, name: &str) -> bool {
        let app = plain(app);
        let Some((_, words)) = self.apps.iter().find(|(key, _)| *key == app) else {
            return false;
        };
        let name = name.to_lowercase();
        words.iter().any(|word| name.contains(word))
    }
}

/// Lowercase `app` with a trailing `.exe` removed.
fn plain(app: &str) -> String {
    let lower = app.trim().to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_owned()
}
