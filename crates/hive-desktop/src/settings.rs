use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use hive_core::{ApprovalMode, Provider, RuntimeOptions, Storage};
use keyring::Entry;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const SETTINGS_KEY: &str = "desktop";
const VAULT_SERVICE: &str = "local.hive.swarm";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Highland,
    TokyoNight,
    Catppuccin,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub provider: Provider,
    pub model: String,
    pub base_url: String,
    pub plan_timeout: u64,
    pub verification_timeout: u64,
    pub command_timeout: u64,
    pub approval_mode: ApprovalMode,
    pub theme: Theme,
    pub dark_mode: bool,
    pub repository: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: Provider::Mistral,
            model: "mistral-large-latest".into(),
            base_url: String::new(),
            plan_timeout: 300,
            verification_timeout: 600,
            command_timeout: 120,
            approval_mode: ApprovalMode::Ask,
            theme: Theme::Highland,
            dark_mode: false,
            repository: String::new(),
        }
    }
}

impl Settings {
    fn validated(mut self) -> Result<Self, String> {
        self.model = self.model.trim().into();
        self.base_url = self.base_url.trim().trim_end_matches('/').into();
        self.repository = self.repository.trim().into();
        if self.model.is_empty() {
            return Err("Model is required".into());
        }
        if self.provider != Provider::Mistral {
            validate_base_url(&self.base_url)?;
        } else {
            self.base_url.clear();
        }
        if !(1..=3600).contains(&self.plan_timeout) {
            return Err("Plan timeout must be between 1 and 3600 seconds".into());
        }
        if !(1..=3600).contains(&self.verification_timeout) {
            return Err("Verification timeout must be between 1 and 3600 seconds".into());
        }
        if !(1..=600).contains(&self.command_timeout) {
            return Err("Command timeout must be between 1 and 600 seconds".into());
        }
        if self.theme == Theme::TokyoNight {
            self.dark_mode = true;
        }
        Ok(self)
    }

    fn runtime(&self, api_key: Option<String>) -> RuntimeOptions {
        RuntimeOptions::new(
            self.provider,
            self.model.clone(),
            (self.provider != Provider::Mistral).then(|| self.base_url.clone()),
            api_key,
            self.command_timeout,
        )
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenSource {
    Vault,
    Session,
    Environment,
    None,
}

#[derive(Debug, Serialize)]
pub struct SettingsView {
    #[serde(flatten)]
    pub settings: Settings,
    pub has_token: bool,
    pub token_source: TokenSource,
    pub vault_available: bool,
    pub vault_error: Option<String>,
}

#[derive(Default)]
pub struct TokenStore {
    session: Mutex<HashMap<Provider, Zeroizing<String>>>,
}

struct TokenLookup {
    value: Option<Zeroizing<String>>,
    source: TokenSource,
    vault_available: bool,
    vault_error: Option<String>,
}

impl TokenStore {
    fn entry(provider: Provider) -> Result<Entry, String> {
        Entry::new(VAULT_SERVICE, &format!("provider:{provider}"))
            .map_err(|error| format!("Could not open the OS credential vault: {error}"))
    }

    fn vault_get(provider: Provider) -> Result<Option<Zeroizing<String>>, String> {
        match Self::entry(provider)?.get_password() {
            Ok(value) if !value.is_empty() => Ok(Some(Zeroizing::new(value))),
            Ok(_) => Ok(None),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(format!("OS credential vault is unavailable: {error}")),
        }
    }

    fn lookup(&self, provider: Provider) -> TokenLookup {
        let session = self
            .session
            .lock()
            .ok()
            .and_then(|entries| entries.get(&provider).cloned());
        let vault = Self::vault_get(provider);
        let vault_available = vault.is_ok();
        let vault_error = vault.as_ref().err().cloned();
        let vault_token = vault.ok().flatten();
        let environment = match provider {
            Provider::Mistral => std::env::var("MISTRAL_API_KEY").ok(),
            Provider::LlamaCpp => std::env::var("HIVE_LLAMA_CPP_API_KEY").ok(),
            Provider::Ollama => None,
        }
        .filter(|value| !value.is_empty())
        .map(Zeroizing::new);
        let (value, source) = if provider == Provider::Ollama {
            (None, TokenSource::None)
        } else if let Some(value) = session {
            (Some(value), TokenSource::Session)
        } else if let Some(value) = vault_token {
            (Some(value), TokenSource::Vault)
        } else if let Some(value) = environment {
            (Some(value), TokenSource::Environment)
        } else {
            (None, TokenSource::None)
        };
        TokenLookup {
            value,
            source,
            vault_available,
            vault_error,
        }
    }

    fn save(&self, provider: Provider, token: String, session_only: bool) -> Result<(), String> {
        if provider == Provider::Ollama {
            return Err("Ollama does not use an API token".into());
        }
        if token.trim().is_empty() {
            return Err("Token is required".into());
        }
        let token = Zeroizing::new(token);
        if session_only {
            self.session
                .lock()
                .map_err(|_| "Session credential lock was poisoned".to_string())?
                .insert(provider, token);
            return Ok(());
        }
        Self::entry(provider)?
            .set_password(token.as_str())
            .map_err(|error| {
                format!(
                    "The token was not saved because the OS credential vault is unavailable: {error}. Choose session-only storage or unlock the vault and try again"
                )
            })?;
        if let Ok(mut entries) = self.session.lock() {
            entries.remove(&provider);
        }
        Ok(())
    }

    fn clear(&self, provider: Provider) -> Result<(), String> {
        if let Ok(mut entries) = self.session.lock() {
            entries.remove(&provider);
        }
        if provider == Provider::Ollama {
            return Ok(());
        }
        match Self::entry(provider)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(format!("Could not remove the vault token: {error}")),
        }
    }
}

#[derive(Clone)]
pub struct SettingsStore {
    storage: Storage,
    tokens: Arc<TokenStore>,
}

impl SettingsStore {
    pub fn new(storage: Storage) -> Self {
        Self {
            storage,
            tokens: Arc::new(TokenStore::default()),
        }
    }

    pub fn load(&self) -> Result<Settings, String> {
        let Some(payload) = self.storage.setting(SETTINGS_KEY).map_err(display)? else {
            return Ok(Settings::default());
        };
        serde_json::from_str(&payload)
            .map_err(|error| format!("Saved settings are invalid: {error}"))
    }

    pub fn save(&self, settings: Settings) -> Result<Settings, String> {
        let settings = settings.validated()?;
        let payload = serde_json::to_string(&settings).map_err(display)?;
        self.storage
            .set_setting(SETTINGS_KEY, &payload)
            .map_err(display)?;
        Ok(settings)
    }

    pub fn view(&self) -> Result<SettingsView, String> {
        let settings = self.load()?;
        let lookup = self.tokens.lookup(settings.provider);
        Ok(SettingsView {
            has_token: lookup.value.is_some(),
            settings,
            token_source: lookup.source,
            vault_available: lookup.vault_available,
            vault_error: lookup.vault_error,
        })
    }

    pub fn runtime(&self) -> Result<(Settings, RuntimeOptions), String> {
        let settings = self.load()?;
        let lookup = self.tokens.lookup(settings.provider);
        let api_key = lookup.value.map(|value| value.to_string());
        if settings.provider == Provider::Mistral && api_key.is_none() {
            return Err(
                "Mistral API token is not configured. Add it in Settings or set MISTRAL_API_KEY"
                    .into(),
            );
        }
        let runtime = settings.runtime(api_key);
        Ok((settings, runtime))
    }

    pub fn save_token(
        &self,
        provider: Provider,
        token: String,
        session_only: bool,
    ) -> Result<SettingsView, String> {
        self.tokens.save(provider, token, session_only)?;
        self.view()
    }

    pub fn clear_token(&self, provider: Provider) -> Result<SettingsView, String> {
        self.tokens.clear(provider)?;
        self.view()
    }
}

fn validate_base_url(value: &str) -> Result<(), String> {
    let Some((scheme, remainder)) = value.split_once("://") else {
        return Err("Base URL must be an HTTP(S) URL".into());
    };
    let authority = remainder.split('/').next().unwrap_or_default();
    if !matches!(scheme, "http" | "https")
        || authority.is_empty()
        || authority.contains('@')
        || remainder.contains(['?', '#'])
        || value.chars().any(char::is_whitespace)
    {
        return Err("Base URL must be an HTTP(S) URL without embedded credentials".into());
    }
    Ok(())
}

fn display(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_settings_require_a_safe_base_url() {
        let mut settings = Settings {
            provider: Provider::Ollama,
            base_url: "http://127.0.0.1:11434/".into(),
            ..Settings::default()
        };
        assert_eq!(
            settings.clone().validated().unwrap().base_url,
            "http://127.0.0.1:11434"
        );
        settings.base_url = "http://user:secret@127.0.0.1:11434".into();
        assert!(settings.clone().validated().is_err());
        settings.base_url = "http://127.0.0.1:11434/?token=secret".into();
        assert!(settings.validated().is_err());
    }

    #[test]
    fn tokyo_night_is_always_dark() {
        let settings = Settings {
            theme: Theme::TokyoNight,
            dark_mode: false,
            ..Settings::default()
        };
        assert!(settings.validated().unwrap().dark_mode);
    }

    #[test]
    fn session_tokens_are_not_part_of_saved_settings() {
        let store = SettingsStore::new(Storage::in_memory().unwrap());
        store
            .tokens
            .save(Provider::Mistral, "test-only-token".into(), true)
            .unwrap();
        store.save(Settings::default()).unwrap();
        let payload = store.storage.setting(SETTINGS_KEY).unwrap().unwrap();
        assert!(!payload.contains("test-only-token"));
        assert!(!payload.contains("token"));
        assert!(
            store
                .tokens
                .session
                .lock()
                .unwrap()
                .contains_key(&Provider::Mistral)
        );
    }
}
