//! Configuration loader — reads `customizations/extensions.toml` from the
//! ZeroClaw config directory.

use super::schema::{ConfigError, ExtensionsConfig};
use std::path::{Path, PathBuf};

/// Default relative path for the extensions config file.
pub const EXTENSIONS_CONFIG_REL_PATH: &str = "customizations/extensions.toml";

/// Load the extensions configuration from the given config directory.
///
/// Returns `Ok(None)` if the file does not exist (all extensions disabled).
/// Returns `Err` if the file exists but is malformed.
pub fn load_extensions_config(
    config_dir: &Path,
) -> Result<Option<ExtensionsConfig>, LoadError> {
    let path = config_dir.join(EXTENSIONS_CONFIG_REL_PATH);
    load_extensions_config_from_path(&path)
}

/// Load the extensions configuration from an explicit path.
pub fn load_extensions_config_from_path(
    path: &Path,
) -> Result<Option<ExtensionsConfig>, LoadError> {
    if !path.exists() {
        return Ok(None);
    }

    let content = std::fs::read_to_string(path).map_err(|e| LoadError::Io {
        path: path.to_path_buf(),
        source: e,
    })?;

    let config: ExtensionsConfig = toml::from_str(&content).map_err(|e| LoadError::Parse {
        path: path.to_path_buf(),
        source: e,
    })?;

    config.validate().map_err(|e| LoadError::Validation {
        path: path.to_path_buf(),
        source: e,
    })?;

    Ok(Some(config))
}

/// Errors that can occur when loading the extensions config.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("failed to read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error("invalid config at {path}: {source}")]
    Validation {
        path: PathBuf,
        #[source]
        source: ConfigError,
    },
}
