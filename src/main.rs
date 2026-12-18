//! Minimalist - A Terminal User Interface (TUI) for Todoist
//!
//! This is the main entry point for the Minimalist application.
//! It handles command-line arguments, configuration loading, and
//! initializes the synchronization service before launching the UI.
//!
//! # Command Line Options
//!
//! * `-h, --help` - Show help message
//! * `-V, --version` - Show version information
//! * `-d, --debug` - Use cache only, without credentials or remote writes
//! * `--generate-config` - Generate a default configuration file
//!
//! # Environment Variables
//!
//! * `TODOIST_API_TOKEN` - Todoist token (or use the private token file)

use anyhow::{Context, Result};
use minimalist::{backend_registry, config, logger, storage, sync, ui};
use std::env;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Main entry point for the Minimalist application.
///
/// This function:
/// 1. Parses command-line arguments
/// 2. Loads configuration
/// 3. Validates the Todoist API token
/// 4. Initializes the sync service
/// 5. Launches the TUI application
///
/// # Errors
///
/// Returns an error if:
/// * Configuration cannot be loaded
/// * API token is not set
/// * Sync service fails to initialize
/// * UI fails to run
#[tokio::main]
async fn main() -> Result<()> {
    // Parse command line arguments
    let args: Vec<String> = env::args().collect();
    let show_help = args.iter().any(|arg| arg == "--help" || arg == "-h");
    let show_version = args.iter().any(|arg| arg == "--version" || arg == "-V");
    let debug_mode = args.iter().any(|arg| arg == "--debug" || arg == "-d");
    let generate_config = args.iter().any(|arg| arg == "--generate-config");

    if show_version {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    if show_help {
        println!("Minimalist - A TUI for Todoist");
        println!();
        println!("USAGE:");
        println!("    minimalist [OPTIONS]");
        println!();
        println!("OPTIONS:");
        println!("    -h, --help           Show this help message");
        println!("    -V, --version        Show version information");
        println!("    -d, --debug          Offline cache only (no token needed)");
        println!("    --generate-config    Generate a default configuration file");
        println!();
        println!("ENVIRONMENT VARIABLES:");
        println!("    TODOIST_API_TOKEN    Todoist token (or use the private token file)");
        println!();
        return Ok(());
    }

    let path = config::Config::get_default_config_path()?;
    let old = dirs::config_dir()
        .context("No config directory")?
        .join("terminalist/config.toml");
    if !path.try_exists()? && old.try_exists()? {
        migrate_config(&old, &path)?;
    }
    // Handle config generation
    if generate_config {
        let config_path = path;
        anyhow::ensure!(
            !config_path.try_exists()?,
            "Configuration already exists: {}",
            config_path.display()
        );

        // Create config directory if it doesn't exist
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory: {}", parent.display()))?;
        }

        config::Config::generate_default_config(&config_path)?;

        return Ok(());
    }

    // Load configuration
    let (config, theme_warnings) = config::Config::load()?;

    // Initialize logger
    logger::init_logger(config.logging.enabled)?;
    if debug_mode {
        log::set_max_level(log::LevelFilter::Debug);
    }

    for warning in &theme_warnings {
        log::warn!("{warning}");
    }

    // Initialize storage
    let local_storage = Arc::new(Mutex::new(storage::LocalStorage::new(debug_mode).await?));

    // Initialize backend registry
    let backend_registry = Arc::new(backend_registry::BackendRegistry::new(local_storage.clone()));

    // Reuse the persisted Todoist backend when present. Updating its credentials also
    // creates the in-memory backend instance needed by the sync service.
    if debug_mode {
        let service = sync::SyncService::new(backend_registry, uuid::Uuid::nil(), true).await?;
        return ui::run_app(service, config, theme_warnings).await;
    }
    let api_token = read_token()?;
    let credentials = serde_json::json!({ "api_token": api_token }).to_string();

    let existing_todoist = backend_registry
        .list_backends()
        .await?
        .into_iter()
        .find(|backend| backend.backend_type == "todoist");

    let backend_uuid = if let Some(backend) = existing_todoist {
        backend_registry.update_backend(&backend.uuid, None, Some(credentials)).await?;
        backend.uuid
    } else {
        backend_registry
            .add_backend("todoist".to_string(), "My Todoist".to_string(), credentials)
            .await?
    };

    // Create sync service with timeout
    let timeout = tokio::time::Duration::from_secs(10);
    match tokio::time::timeout(
        timeout,
        sync::SyncService::new(backend_registry.clone(), backend_uuid, debug_mode),
    )
    .await
    {
        Ok(Ok(sync_service)) => {
            ui::run_app(sync_service, config, theme_warnings).await?;
        }
        Ok(Err(e)) => {
            return Err(e);
        }
        Err(_) => {
            return Err(anyhow::anyhow!("Sync service creation timed out"));
        }
    }

    Ok(())
}

fn migrate_config(old: &std::path::Path, path: &std::path::Path) -> Result<()> {
    let dir = path.parent().context("Missing configuration directory")?;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(uuid::Uuid::new_v4().to_string());
    let result = std::fs::copy(old, &tmp).and_then(|_| std::fs::hard_link(&tmp, path));
    let _ = std::fs::remove_file(tmp);
    result.context("Cannot migrate legacy config")
}
fn read_token() -> Result<String> {
    if let Ok(token) = env::var("TODOIST_API_TOKEN") {
        if !token.trim().is_empty() {
            return Ok(token.trim().into());
        }
    }
    let path = config::Config::get_xdg_config_dir()?.join("token");
    read_private_token(&path)
}
fn read_private_token(path: &std::path::Path) -> Result<String> {
    use std::io::Read;
    let meta = path
        .symlink_metadata()
        .with_context(|| format!("Set TODOIST_API_TOKEN or create {} (0600)", path.display()))?;
    anyhow::ensure!(meta.is_file(), "Token must be a regular file, not a symlink");
    let mut file = std::fs::File::open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let opened = file.metadata()?;
        anyhow::ensure!(
            opened.mode() & 0o777 == 0o600 && opened.ino() == meta.ino() && opened.dev() == meta.dev(),
            "Token file must have mode 0600"
        );
    }
    let mut token = String::new();
    file.read_to_string(&mut token)?;
    anyhow::ensure!(token.split_whitespace().count() == 1, "Expected a single Todoist token");
    Ok(token.trim().into())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    #[test]
    fn private_token_and_non_destructive_config_migration() {
        let dir = env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let old = dir.join("old");
        let new = dir.join("new");
        std::fs::write(&old, "example\n").unwrap();
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read_private_token(&old).is_err());
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_private_token(&old).unwrap(), "example");
        migrate_config(&old, &new).unwrap();
        std::fs::write(&new, "updated").unwrap();
        assert!(migrate_config(&old, &new).is_err());
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "updated");
        assert_eq!(std::fs::read_to_string(old).unwrap(), "example\n");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
