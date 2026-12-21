//! Minimalist - a terminal Todoist client.
use anyhow::{Context, Result};
use minimalist::{auth, backend_registry, config, logger, onboarding, storage, sync, ui};
use std::{env, io::Write, sync::Arc};
use tokio::sync::Mutex;

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let show_help = has("--help") || has("-h");
    let show_version = has("--version") || has("-V");
    let debug_mode = has("--debug") || has("-d");
    let generate_config = has("--generate-config");
    let connect = has("--connect");
    let purge = has("--purge");
    let yes = has("--yes");

    if show_version {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    if show_help {
        println!("Minimalist - a terminal Todoist client");
        println!();
        println!("USAGE:");
        println!("    minimalist [OPTIONS]");
        println!();
        println!("OPTIONS:");
        println!("    -h, --help           Show this help message");
        println!("    -V, --version        Show version information");
        println!("    -d, --debug          Offline cache only (no token needed)");
        println!("    --generate-config    Generate a default configuration file");
        println!("    --connect            Open the Todoist token setup screen");
        println!("    --purge              Remove Minimalist config, cache and local data");
        println!("    --yes                Confirm --purge without an interactive prompt");
        println!();
        println!("ENVIRONMENT:");
        println!("    TODOIST_API_TOKEN   Optional token; overrides the saved token file");
        return Ok(());
    }

    anyhow::ensure!(!(debug_mode && connect), "Use either --debug or --connect, not both");
    anyhow::ensure!(!yes || purge, "--yes can only be used together with --purge");

    if purge {
        if !yes {
            eprint!("Remove all local Minimalist settings, saved token, cache and task data? [y/N] ");
            std::io::stderr().flush()?;
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer)?;
            if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
                println!("Purge cancelled.");
                return Ok(());
            }
        }
        let removed = auth::purge_user_data()?;
        println!("Removed {removed} Minimalist data director(ies).");
        println!("This does not revoke the API token at Todoist.");
        return Ok(());
    }

    let path = config::Config::get_default_config_path()?;
    let old = dirs::config_dir()
        .context("No config directory")?
        .join("terminalist/config.toml");
    if !path.try_exists()? && old.try_exists()? {
        migrate_config(&old, &path)?;
    }

    if generate_config {
        anyhow::ensure!(!path.try_exists()?, "Configuration already exists: {}", path.display());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory: {}", parent.display()))?;
        }
        config::Config::generate_default_config(&path)?;
        return Ok(());
    }

    let (config, theme_warnings) = config::Config::load()?;
    logger::init_logger(config.logging.enabled)?;
    if debug_mode {
        log::set_max_level(log::LevelFilter::Debug);
    }
    for warning in &theme_warnings {
        log::warn!("{warning}");
    }

    // The setup wizard runs before opening SQLite. The regular Enter path saves
    // a verified token; Shift+Enter keeps it only in the in-memory session.
    let auth_session = if debug_mode {
        None
    } else if connect {
        onboarding::run().await?
    } else if let Some(token) = auth::load_token()? {
        Some(onboarding::AuthSession { token, persist: true })
    } else {
        onboarding::run().await?
    };
    let session_only = auth_session.as_ref().is_some_and(|session| !session.persist);
    let api_token = auth_session.map(|session| session.token);

    if !debug_mode && api_token.is_none() {
        return Ok(());
    }

    let local_storage = Arc::new(Mutex::new(storage::LocalStorage::new(debug_mode).await?));
    let backend_registry = Arc::new(backend_registry::BackendRegistry::new(local_storage.clone()));

    if debug_mode {
        let service = sync::SyncService::new(backend_registry, uuid::Uuid::nil(), true).await?;
        return ui::run_app(service, config, theme_warnings).await;
    }

    let credentials = serde_json::json!({ "api_token": api_token.expect("connected token") }).to_string();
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

    let timeout = tokio::time::Duration::from_secs(10);
    match tokio::time::timeout(
        timeout,
        sync::SyncService::new(backend_registry.clone(), backend_uuid, false),
    )
    .await
    {
        Ok(Ok(sync_service)) => {
            let result = ui::run_app(sync_service, config, theme_warnings).await;
            if session_only {
                // Releasing the process-local registry drops the temporary backend
                // and its in-memory token. The SQLite task cache remains untouched.
                drop(backend_registry);
            }
            result?;
        },
        Ok(Err(error)) => return Err(error),
        Err(_) => return Err(anyhow::anyhow!("Sync service creation timed out")),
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn config_migration_is_non_destructive() {
        let dir = env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let old = dir.join("old");
        let new = dir.join("new");
        std::fs::write(&old, "legacy-config").unwrap();
        migrate_config(&old, &new).unwrap();
        std::fs::write(&new, "updated-config").unwrap();
        assert!(migrate_config(&old, &new).is_err());
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "updated-config");
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "legacy-config");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
