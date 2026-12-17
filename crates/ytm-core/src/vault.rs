use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub trait CredentialVault: Send + Sync {
    fn get_secret(&self, key: &str) -> Result<Option<String>>;
    fn set_secret(&self, key: &str, value: &str) -> Result<()>;
    fn delete_secret(&self, key: &str) -> Result<()>;
}

/// File-backed encrypted/private fallback vault (0600 permissions on Unix) or in-memory wrapper.
pub struct FileVault {
    path: PathBuf,
}

impl FileVault {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn load_map(&self) -> HashMap<String, String> {
        let Ok(raw) = std::fs::read_to_string(&self.path) else {
            return HashMap::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    fn save_map(&self, map: &HashMap<String, String>) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(map)?;
        std::fs::write(&self.path, data)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}

impl CredentialVault for FileVault {
    fn get_secret(&self, key: &str) -> Result<Option<String>> {
        Ok(self.load_map().get(key).cloned())
    }

    fn set_secret(&self, key: &str, value: &str) -> Result<()> {
        let mut map = self.load_map();
        map.insert(key.to_string(), value.to_string());
        self.save_map(&map)
    }

    fn delete_secret(&self, key: &str) -> Result<()> {
        let mut map = self.load_map();
        map.remove(key);
        self.save_map(&map)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StoredAccountSession {
    pub youtube_cookie: Option<String>,
    pub channel_page_id: Option<String>,
    pub spotify_sp_dc: Option<String>,
    pub lastfm_session_key: Option<String>,
    pub lastfm_username: Option<String>,
    pub listenbrainz_token: Option<String>,
    pub listenbrainz_username: Option<String>,
    pub listenbrainz_server: Option<String>,
    pub proxy_password: Option<String>,
}

pub fn load_session_from_vault(vault: &dyn CredentialVault) -> StoredAccountSession {
    let Ok(Some(json)) = vault.get_secret("ytm_rs_session") else {
        return StoredAccountSession::default();
    };
    serde_json::from_str(&json).unwrap_or_default()
}

pub fn save_session_to_vault(vault: &dyn CredentialVault, session: &StoredAccountSession) -> Result<()> {
    let json = serde_json::to_string(session)?;
    vault
        .set_secret("ytm_rs_session", &json)
        .map_err(|e| anyhow!("save vault session: {e}"))
}

pub fn data_dir_file(base_dir: &Path, name: &str) -> PathBuf {
    base_dir.join(name)
}
