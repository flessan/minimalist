//! Secure local token storage and Todoist credential verification.
use anyhow::{bail, Context, Result};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

pub const TODOIST_DEVELOPER_URL: &str =
    "https://app.todoist.com/app/settings/integrations/developer";
const TODOIST_PROFILE_URL: &str = "https://api.todoist.com/api/v1/user";

pub fn token_path() -> Result<PathBuf> {
    dirs::config_dir()
        .map(|dir| dir.join("minimalist").join("token"))
        .context("Could not determine the XDG config directory")
}

pub fn load_token() -> Result<Option<String>> {
    if let Ok(token) = std::env::var("TODOIST_API_TOKEN") {
        if !token.trim().is_empty() {
            validate_token_shape(token.trim())?;
            return Ok(Some(token.trim().to_owned()));
        }
    }

    let path = token_path()?;
    match fs::symlink_metadata(&path) {
        Ok(_) => read_private_token(&path).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Cannot inspect {}", path.display())),
    }
}

pub fn save_token(token: &str) -> Result<()> {
    validate_token_shape(token)?;
    save_token_to(&token_path()?, token)
}

fn save_token_to(path: &Path, token: &str) -> Result<()> {
    let parent = path.parent().context("Token path has no parent directory")?;
    fs::create_dir_all(parent)
        .with_context(|| format!("Cannot create config directory {}", parent.display()))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
    }

    let temporary = parent.join(format!(".token-{}.tmp", uuid::Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let result = (|| -> Result<()> {
        let mut file = options.open(&temporary)?;
        file.write_all(token.as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
            .with_context(|| format!("Cannot save token to {}", path.display()))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }

        File::open(parent)?.sync_all()?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub fn read_private_token(path: &Path) -> Result<String> {
    let meta = path
        .symlink_metadata()
        .with_context(|| format!("Cannot read {}; use the in-app connect screen", path.display()))?;
    anyhow::ensure!(meta.is_file(), "Token must be a regular file, not a symlink");

    let mut file = File::open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let opened = file.metadata()?;
        anyhow::ensure!(
            opened.mode() & 0o777 == 0o600 && opened.ino() == meta.ino() && opened.dev() == meta.dev(),
            "Token file must have mode 0600 and must not be replaced while opening"
        );
    }

    let mut token = String::new();
    file.read_to_string(&mut token)?;
    let token = token.trim();
    validate_token_shape(token)?;
    Ok(token.to_owned())
}

fn validate_token_shape(token: &str) -> Result<()> {
    anyhow::ensure!(!token.is_empty(), "Todoist token cannot be empty");
    anyhow::ensure!(
        !token.chars().any(char::is_whitespace),
        "Expected one Todoist API token without whitespace"
    );
    anyhow::ensure!(token.len() <= 4096, "Todoist token is unexpectedly long");
    Ok(())
}

/// Remove only the locally saved credential. This does not revoke the token at Todoist.
pub fn remove_saved_token() -> Result<bool> {
    let path = token_path()?;
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_dir() => bail!("Refusing to remove a directory at {}", path.display()),
        Ok(_) => {
            fs::remove_file(&path).with_context(|| format!("Cannot remove {}", path.display()))?;
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("Cannot inspect {}", path.display())),
    }
}

/// Explicitly remove Minimalist's XDG config, data and cache directories.
/// This is opt-in; a package uninstall must not silently erase user files.
pub fn purge_user_data() -> Result<usize> {
    let mut removed = 0;
    for base in [dirs::config_dir(), dirs::data_dir(), dirs::cache_dir()]
        .into_iter()
        .flatten()
    {
        if remove_app_directory(&base.join("minimalist"))? {
            removed += 1;
        }
    }
    Ok(removed)
}

fn remove_app_directory(path: &Path) -> Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error).with_context(|| format!("Cannot inspect {}", path.display())),
    };

    if meta.file_type().is_symlink() {
        fs::remove_file(path)?;
    } else if meta.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(true)
}

/// Verify a credential against Todoist before persisting it.
/// Response bodies and the token itself are never included in errors or logs.
pub async fn validate_todoist_token(token: &str) -> Result<()> {
    validate_token_shape(token)?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
        .context("Could not initialize the HTTPS client")?;

    let response = client
        .get(TODOIST_PROFILE_URL)
        .bearer_auth(token)
        .send()
        .await
        .context("Could not reach Todoist. Check your network and try again.")?;

    match response.status() {
        status if status.is_success() => Ok(()),
        reqwest::StatusCode::UNAUTHORIZED => {
            bail!("Todoist rejected this token. Check that it was copied completely.")
        }
        reqwest::StatusCode::FORBIDDEN => bail!("Todoist denied access to this account."),
        reqwest::StatusCode::TOO_MANY_REQUESTS => {
            bail!("Todoist rate-limited the connection. Wait a moment and retry.")
        }
        status => bail!("Todoist returned HTTP {} while verifying the token.", status.as_u16()),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn token_is_saved_private_and_can_be_read() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = root.join("minimalist/token");
        save_token_to(&path, "fixture-token").unwrap();
        let metadata = fs::metadata(&path).unwrap();
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        assert_eq!(read_private_token(&path).unwrap(), "fixture-token");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn token_shape_rejects_empty_and_whitespace() {
        assert!(validate_token_shape("").is_err());
        assert!(validate_token_shape("a token").is_err());
        assert!(validate_token_shape("fixture-token").is_ok());
    }

    #[test]
    fn purge_removes_only_the_requested_directory() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let app = root.join("minimalist");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("token"), "fixture").unwrap();
        assert!(remove_app_directory(&app).unwrap());
        assert!(!app.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
