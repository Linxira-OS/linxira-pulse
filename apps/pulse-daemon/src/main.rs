use std::{env, net::SocketAddr, path::PathBuf};

use pulse_daemon::build_app;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

const DEFAULT_BIND: &str = "127.0.0.1:4891";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

    let bind = env::var("LINXIRA_PULSE_BIND").unwrap_or_else(|_| DEFAULT_BIND.into());
    let address: SocketAddr = bind.parse()?;
    let data_dir =
        env::var("LINXIRA_PULSE_DATA_DIR").map_or_else(|_| PathBuf::from("data"), PathBuf::from);
    let app = build_app(&data_dir)?;
    let listener = tokio::net::TcpListener::bind(address).await?;

    info!(%address, data_dir = %data_dir.display(), "starting Linxira Pulse daemon");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        warn!(%error, "failed to install shutdown signal handler");
    }
}
