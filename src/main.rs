use anyhow::{Context, Result};
use hex::FromHex;
use k256::ecdsa::SigningKey;
use rustls::crypto::ring::default_provider;
use std::{process::Stdio, time::Duration};
use tokio::{process::Command, time::sleep};
use tracing::info;
use tracing_subscriber::EnvFilter;

use celestia_grpc::{GrpcClient, TxConfig};
use celestia_proto::cosmos::bank::v1beta1::MsgSend;
use celestia_types::state::{Address, Coin};

#[tokio::main]
async fn main() -> Result<()> {
    // Fallback to "info" if RUST_LOG is unset or invalid.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();

    default_provider()
        .install_default()
        .expect("TLS provider required for client (even if only plaintext)");
    dotenvy::from_filename("dev.env").context("failed to load dev.env")?;

    let rpc_status =
        std::env::var("RPC_STATUS_SOCKET").context("Missing RPC_STATUS_SOCKET in dev.env")?;
    let grpc = std::env::var("GRPC_SOCKET").context("Missing GRPC_SOCKET in dev.env")?;

    let sk_raw = std::env::var("DEV_PRIVKEY_HEX").context("Missing DEV_PRIVKEY_HEX in dev.env")?;
    let sk_hex = sk_raw.strip_prefix("0x").unwrap_or(&sk_raw);
    let sk_bytes: [u8; 32] =
        <[u8; 32]>::from_hex(sk_hex).context("DEV_PRIVKEY_HEX must be 32-byte hex (64 chars)")?;
    let signing_key = SigningKey::from_bytes(&sk_bytes.into())
        .context("failed to parse SigningKey from DEV_PRIVKEY_HEX")?;

    let dev_addr = Address::from_account_veryfing_key(*signing_key.verifying_key());
    info!("Dev address: {}", dev_addr);

    info!("Bringing up `celestia-appd` via docker compose");
    docker_up().await?;

    info!(
        "waiting for `celestia-appd` RPC to become healthy: {}",
        rpc_status
    );

    info!("Building Celestia gRPC client: {}", grpc);
    let client = GrpcClient::builder()
        .url(grpc)
        .signer_keypair(signing_key)
        .build()
        .context("build GrpcClient")?;

    wait_for_fist_block(&client).await?;

    let chain_id = client
        .chain_id()
        .await
        .context("cannot obtain `chain_id`")?;
    info!(%chain_id, "connected GrpcClient");

    // Send 100 uTIA to self
    let msg = MsgSend {
        from_address: dev_addr.to_string(),
        to_address: dev_addr.to_string(),
        amount: vec![Coin::utia(100).into()],
    };

    let tx_info = client
        .submit_message(msg, TxConfig::default())
        .await
        .context("submit_message")?;

    info!(
        "tx accepted: hash={} height={}",
        tx_info.hash, tx_info.height
    );

    docker_down().await
}

async fn docker_up() -> Result<()> {
    let (bin, args) = (
        which::which("docker")?,
        vec!["compose", "up", "-d", "--wait"],
    );
    let _ = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .kill_on_drop(true) // be defensive on task cancellation
        .status()
        .await
        .context("failed to spawn `docker compose up -d`")?;

    Ok(())
}

async fn docker_down() -> Result<()> {
    let (bin, args) = (which::which("docker")?, vec!["compose", "down"]);
    let _ = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .kill_on_drop(true) // be defensive on task cancellation
        .status()
        .await
        .context("failed to spawn `docker compose down`")?;
    Ok(())
}

/// No transactions possible till after genesis block
async fn wait_for_fist_block(client: &GrpcClient) -> Result<()> {
    let timeout_seconds = 10;
    for i in 0..timeout_seconds {
        match client.get_block_by_height(1).await {
            Ok(_) => {
                info!(attempt = i, "gRPC ready for transactions");
                return Ok(());
            }
            _ => sleep(Duration::from_secs(1)).await,
        }
    }

    anyhow::bail!(
        "no post-genesis block found. after {} seconds",
        timeout_seconds
    )
}
