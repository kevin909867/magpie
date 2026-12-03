use std::{
    env,
    net::SocketAddr,
    path::{Path, PathBuf},
};

/// How much to trust forwarding headers. Only `Cloudflare` is recognised in v1;
/// anything else falls back to the peer address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustProxy {
    None,
    Cloudflare,
}

impl TrustProxy {
    pub fn from_env(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some("cloudflare") => Self::Cloudflare,
            _ => Self::None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Cloudflare => "cloudflare",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("invalid {name}: {value}")]
    Invalid { name: &'static str, value: String },
    #[error("cannot create {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    pub catalog_dir: PathBuf,
    pub public_url: Option<String>,
    pub trust_proxy: TrustProxy,
    pub debug: bool,
    pub max_upload_mb: u64,
    pub default_timezone: String,
    pub version: &'static str,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let bind_raw = env::var("MAGPIE_BIND").unwrap_or_else(|_| "0.0.0.0:80".into());
        let bind = bind_raw.parse().map_err(|_| ConfigError::Invalid {
            name: "MAGPIE_BIND",
            value: bind_raw,
        })?;

        let max_upload_mb = match env::var("MAGPIE_MAX_UPLOAD_MB") {
            Ok(v) => v.parse().map_err(|_| ConfigError::Invalid {
                name: "MAGPIE_MAX_UPLOAD_MB",
                value: v,
            })?,
            Err(_) => 50,
        };

        Ok(Self {
            bind,
            data_dir: env::var("MAGPIE_DATA")
                .unwrap_or_else(|_| "/data".into())
                .into(),
            catalog_dir: env::var("MAGPIE_CATALOG")
                .unwrap_or_else(|_| "catalog".into())
                .into(),
            public_url: env::var("MAGPIE_PUBLIC_URL").ok().filter(|v| !v.is_empty()),
            trust_proxy: TrustProxy::from_env(env::var("MAGPIE_TRUST_PROXY").ok().as_deref()),
            debug: matches!(
                env::var("MAGPIE_DEBUG").ok().as_deref(),
                Some("1") | Some("true") | Some("on")
            ),
            max_upload_mb,
            default_timezone: env::var("TZ").unwrap_or_else(|_| "inherit".into()),
            version: env!("CARGO_PKG_VERSION"),
        })
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("magpie.db")
    }

    pub fn keyring_path(&self) -> PathBuf {
        self.data_dir.join("keyring.json")
    }

    pub fn setup_token_path(&self) -> PathBuf {
        self.data_dir.join("setup.token")
    }

    pub fn tools_dir(&self) -> PathBuf {
        self.data_dir.join("tools")
    }

    pub fn evidence_dir(&self) -> PathBuf {
        self.data_dir.join("evidence")
    }

    pub fn photos_dir(&self) -> PathBuf {
        self.data_dir.join("identity-photos")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.data_dir.join("cache")
    }

    pub fn debug_dir(&self) -> PathBuf {
        self.data_dir.join("debug")
    }

    /// Create the `/data` layout with owner-only permissions.
    pub fn ensure_dirs(&self) -> Result<(), ConfigError> {
        for dir in [
            self.data_dir.clone(),
            self.tools_dir(),
            self.evidence_dir(),
            self.photos_dir(),
            self.cache_dir(),
            self.debug_dir(),
        ] {
            create_private_dir(&dir)?;
        }
        Ok(())
    }

    /// Session cookies are `Secure` unless the listener is loopback or the
    /// operator explicitly opts out for a local HTTP setup.
    pub fn secure_cookies(&self) -> bool {
        cookie_secure_for(self.bind, env::var("MAGPIE_COOKIE_SECURE").ok().as_deref())
    }

    /// Absolute base URL used in exports and the AGPL source offer.
    pub fn base_url(&self) -> String {
        self.public_url
            .clone()
            .unwrap_or_else(|| format!("http://{}", self.bind))
    }
}

fn cookie_secure_for(bind: SocketAddr, explicit: Option<&str>) -> bool {
    match explicit.map(str::trim) {
        Some("true") | Some("1") | Some("always") => true,
        Some("false") | Some("0") | Some("never") => false,
        _ => !bind.ip().is_loopback(),
    }
}

fn create_private_dir(path: &Path) -> Result<(), ConfigError> {
    std::fs::create_dir_all(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_cookies_default_by_listener() {
        assert!(!cookie_secure_for("127.0.0.1:8080".parse().unwrap(), None));
        assert!(!cookie_secure_for("[::1]:8080".parse().unwrap(), None));
        assert!(cookie_secure_for("0.0.0.0:80".parse().unwrap(), None));
        assert!(cookie_secure_for("10.0.0.5:80".parse().unwrap(), None));
    }

    #[test]
    fn secure_cookies_can_be_overridden() {
        let loopback = "127.0.0.1:8080".parse().unwrap();
        assert!(cookie_secure_for(loopback, Some("true")));
        assert!(!cookie_secure_for(loopback, Some("never")));
        assert!(!cookie_secure_for(
            "0.0.0.0:80".parse().unwrap(),
            Some("false")
        ));
    }
}
