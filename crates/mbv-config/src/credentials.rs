// Per-Service secret files and the Local-daemon Control credential.

use super::{ConfigError, ServiceKind, state_dir};
use std::path::PathBuf;

/// ── Per-Service secrets ──────────────────────────────────────────────
/// Each configured Remote Service gets its own mode-0600 secret file
/// holding the API token/credential, separate from config.toml.
///
/// Path to the secret file for a given Service kind.
/// Files live under `state_dir()/secrets/` for isolation.
#[must_use]
pub fn service_secret_path(kind: ServiceKind) -> PathBuf {
    state_dir()
        .join("secrets")
        .join(format!("{}.json", kind.secret_name()))
}

/// Atomically write a Service secret, restricting to owner-only
/// permissions on Unix. Uses the same tmp+rename pattern as
/// `save_queue_state` and `save_last_remote_connection_at`.
pub fn save_service_secret(kind: ServiceKind, secret: &str) -> Result<(), ConfigError> {
    save_service_secret_at(secret, &service_secret_path(kind))
}

pub(super) fn save_service_secret_at(
    secret: &str,
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    let json = serde_json::json!({"token": secret});
    write_private_json_at(&json.to_string(), path)
}

/// Atomically write `text` to a mode-0600 file, restricting to owner-only
/// permissions on Unix. Uses the same tmp+rename pattern as
/// `save_queue_state` and `save_last_remote_connection_at`.
///
/// Every secret file this crate writes goes through it, so no writer can
/// publish a secret with the umask's permissions: the temporary file is
/// restricted before the rename, never after.
pub(super) fn write_private_json_at(text: &str, path: &std::path::Path) -> Result<(), ConfigError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| {
            ConfigError::credentials(format!("create secrets directory {}: {e}", dir.display()))
        })?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)
        .map_err(|e| ConfigError::credentials(format!("write {}: {e}", tmp.display())))?;
    // Restrict to owner-only before renaming into place
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| ConfigError::credentials(format!("chmod 0600 {}: {e}", tmp.display())))?;
    };
    std::fs::rename(&tmp, path).map_err(|e| {
        ConfigError::credentials(format!(
            "rename {} to {}: {e}",
            tmp.display(),
            path.display()
        ))
    })
}

/// Load a Service secret from its dedicated file. Returns `None` when
/// the file does not exist or cannot be parsed.
#[must_use]
pub fn load_service_secret(kind: ServiceKind) -> Option<String> {
    let path = service_secret_path(kind);
    let text = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let token = v["token"].as_str()?.to_string();
    if token.is_empty() {
        return None;
    }
    Some(token)
}

/// Whether a Service's secret file is saved, without reading or parsing it: a
/// presence check for a reader that runs on every repaint. One `stat` answers
/// it where [`load_service_secret`] reads and parses the file. Every writer
/// saves a non-empty token atomically, so a present file holds a usable
/// secret.
#[must_use]
pub fn service_secret_saved(kind: ServiceKind) -> bool {
    service_secret_path(kind).is_file()
}

/// Remove a Service's secret file. No error if absent.
pub fn clear_service_secret(kind: ServiceKind) {
    let _ = clear_service_secret_result(kind);
}

pub fn clear_service_secret_result(kind: ServiceKind) -> Result<(), ConfigError> {
    let path = service_secret_path(kind);
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(ConfigError::credentials(format!(
                "remove {}: {e}",
                path.display()
            )));
        }
    }
    // Also clean up any orphaned tmp file
    match std::fs::remove_file(path.with_extension("json.tmp")) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(ConfigError::credentials(format!(
                "remove Emby secret temporary file: {e}"
            )));
        }
    }
    Ok(())
}

/// ── OPDS secret ──────────────────────────────────────────────────────
/// The OPDS catalog is a Service without an `mbv_queue::ServiceKind` (it
/// publishes no playable item), so its secret file is named here instead of by
/// [`service_secret_path`]. It sits beside the per-Service secrets and every
/// writer publishes it through the same atomic mode-0600 helper.
///
/// The file holds the password alone: the server URL and username are not
/// secrets and live in `[opds]` in `config.toml` (change
/// `add-opds-ebook-reader`, design D3).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OpdsSecret {
    pub password: String,
}

/// Path to the OPDS secret file.
#[must_use]
pub fn opds_secret_path() -> PathBuf {
    state_dir().join("secrets").join("opds.json")
}

/// Atomically write the OPDS secret, mode 0600 on Unix.
pub fn save_opds_secret(secret: &OpdsSecret) -> Result<(), ConfigError> {
    save_opds_secret_at(secret, &opds_secret_path())
}

pub(super) fn save_opds_secret_at(
    secret: &OpdsSecret,
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    let text = serde_json::to_string(secret)
        .map_err(|e| ConfigError::credentials(format!("serialize OPDS secret: {e}")))?;
    write_private_json_at(&text, path)
}

/// Load the OPDS password. Returns `None` when the file does not exist, cannot
/// be parsed, or holds an empty password.
#[must_use]
pub fn load_opds_secret() -> Option<String> {
    let text = std::fs::read_to_string(opds_secret_path()).ok()?;
    let secret: OpdsSecret = serde_json::from_str(&text).ok()?;
    (!secret.password.is_empty()).then_some(secret.password)
}

/// Remove the OPDS secret file and any orphaned temporary file. No error if
/// absent.
pub fn clear_opds_secret_result() -> Result<(), ConfigError> {
    clear_opds_secret_result_at(&opds_secret_path())
}

pub(super) fn clear_opds_secret_result_at(path: &std::path::Path) -> Result<(), ConfigError> {
    for file in [path.to_path_buf(), path.with_extension("json.tmp")] {
        match std::fs::remove_file(&file) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(ConfigError::credentials(format!(
                    "remove OPDS secret {}: {error}",
                    file.display()
                )));
            }
        }
    }
    Ok(())
}

/// ── Control credential ───────────────────────────────────────────────
/// Per-Local-daemon secret authorising ctrl clients. Independent of all
/// Service credentials, so the daemon can be reached before any Remote
/// Service is configured.
///
/// Path to the Local daemon Control credential file. This lives under
/// `state_dir()` so it is per-user and survives daemon restarts.
#[must_use]
pub fn control_credential_path() -> PathBuf {
    state_dir().join("control_credential.json")
}

pub(super) fn write_control_credential_temp(
    secret: &str,
    path: &std::path::Path,
) -> Result<PathBuf, ConfigError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| {
            ConfigError::credentials(format!("create directory {}: {e}", dir.display()))
        })?;
    }
    let text = serde_json::json!({"credential": secret}).to_string();
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("control_credential.json");
    let tmp = path.with_file_name(format!("{name}.{}.tmp", uuid::Uuid::new_v4()));
    std::fs::write(&tmp, text)
        .map_err(|e| ConfigError::credentials(format!("write {}: {e}", tmp.display())))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| ConfigError::credentials(format!("chmod 0600 {}: {e}", tmp.display())))?;
    };
    Ok(tmp)
}

/// Atomically write the Control credential (mode 0600) using a unique temp file.
pub fn save_control_credential(secret: &str) -> Result<(), ConfigError> {
    let path = control_credential_path();
    let tmp = write_control_credential_temp(secret, &path)?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        ConfigError::credentials(format!(
            "rename {} to {}: {e}",
            tmp.display(),
            path.display()
        ))
    })
}

/// Load the stable Local-daemon Control credential, creating it on first use.
/// This credential has no relationship to any Remote Service secret.
pub fn load_or_create_control_credential() -> Result<String, ConfigError> {
    if let Some(credential) = load_control_credential() {
        return Ok(credential);
    }

    let path = control_credential_path();
    let credential = uuid::Uuid::new_v4().to_string();
    let tmp = write_control_credential_temp(&credential, &path)?;
    match std::fs::hard_link(&tmp, &path) {
        Ok(()) => {
            let _ = std::fs::remove_file(&tmp);
            Ok(credential)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let _ = std::fs::remove_file(&tmp);
            load_control_credential().ok_or_else(|| {
                ConfigError::credentials(format!(
                    "load concurrently created Control credential {}",
                    path.display()
                ))
            })
        }
        Err(error) => {
            let _ = std::fs::remove_file(&tmp);
            Err(ConfigError::credentials(format!(
                "publish {} as {}: {error}",
                tmp.display(),
                path.display()
            )))
        }
    }
}

/// Load the Control credential. Returns `None` when the file does not
/// exist or cannot be parsed.
#[must_use]
pub fn load_control_credential() -> Option<String> {
    let path = control_credential_path();
    let text = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let cred = v["credential"].as_str()?.to_string();
    if cred.is_empty() {
        return None;
    }
    Some(cred)
}

/// Remove the Control credential file.
pub fn clear_control_credential() {
    let _ = clear_control_credential_result();
}

pub fn clear_control_credential_result() -> Result<(), ConfigError> {
    let path = control_credential_path();
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(ConfigError::credentials(format!(
                "remove {}: {error}",
                path.display()
            )));
        }
    }
    match std::fs::remove_file(path.with_extension("json.tmp")) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(ConfigError::credentials(format!(
                "remove Control credential temporary file: {error}"
            )));
        }
    }
    Ok(())
}
