use std::time::Duration;
use tracing::{info, error};
use clipboard_sync::{
    clipboard::ClipboardMonitor,
    firebase::FirebaseClient,
    config::Config,
    auth::AuthManager,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    info!("Starting clipboard-sync daemon...");

    // Load configuration
    let config = Config::load().await?;
    info!("Configuration loaded from: {}", config.config_path.display());

    // Initialize auth
    let mut auth = AuthManager::new(&config).await?;
    
    // Check if user is authenticated, if not prompt login
    if !auth.is_authenticated().await? {
        info!("User not authenticated. Starting Google OAuth flow...");
        auth.authenticate().await?;
    }
    info!("User authenticated successfully");

    // Initialize Firebase client
    let firebase = FirebaseClient::new(&config, &auth).await?;
    info!("Firebase client initialized");

    // Initialize clipboard monitor
    let mut clipboard = ClipboardMonitor::new(&config);
    info!("Clipboard monitor initialized");

    // Main sync loop
    let sync_interval = Duration::from_millis(config.daemon.polling_interval_ms);
    let cleanup_interval = Duration::from_secs(24 * 60 * 60); // 24 hours
    
    let mut last_cleanup = std::time::Instant::now();
    let mut interval = tokio::time::interval(sync_interval);

    loop {
        tokio::select! {
            _ = interval.tick() => {
                // Monitor clipboard for changes
                match clipboard.check_for_changes().await {
                    Ok(Some(change)) => {
                        info!("Clipboard change detected: {:?}", change.item_type);
                        
                        // Upload to Firebase
                        if let Err(e) = firebase.upload_clipboard_item(&change).await {
                            error!("Failed to upload clipboard item: {}", e);
                        }
                    }
                    Ok(None) => {
                        // No changes
                    }
                    Err(e) => {
                        error!("Error checking clipboard: {}", e);
                    }
                }

                // Listen for updates from other devices
                match firebase.sync_from_cloud().await {
                    Ok(Some(item)) => {
                        if let Err(e) = clipboard.set_clipboard_from_item(&item).await {
                            error!("Failed to set clipboard: {}", e);
                        } else {
                            info!("Clipboard synced from cloud");
                        }
                    }
                    Ok(None) => {
                        // No updates
                    }
                    Err(e) => {
                        error!("Error syncing from cloud: {}", e);
                    }
                }
            }

            // Cleanup old items every 24 hours
            _ = tokio::time::sleep(Duration::from_secs(1)), if last_cleanup.elapsed() > cleanup_interval => {
                info!("Running 24h cleanup job...");
                
                match firebase.cleanup_old_items().await {
                    Ok(deleted_count) => {
                        info!("Cleanup completed. Deleted {} old items", deleted_count);
                        last_cleanup = std::time::Instant::now();
                    }
                    Err(e) => {
                        error!("Cleanup failed: {}", e);
                    }
                }
            }
        }
    }
}
