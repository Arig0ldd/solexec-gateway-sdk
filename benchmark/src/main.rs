#![allow(deprecated)]
use anyhow::{Context, Result};
use serde_json::json;
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::{
    commitment_config::CommitmentConfig,
    hash::Hash,
    pubkey::Pubkey,
    signature::{read_keypair_file, Keypair, Signer},
    system_instruction,
    transaction::Transaction,
};
use std::{env, str::FromStr, time::{Duration, Instant}};
use tonic::transport::{Channel, ClientTlsConfig};

pub mod pb {
    tonic::include_proto!("execution_gateway");
}

use pb::{execution_gateway_client::ExecutionGatewayClient, BundleRequest};

// Official Jito Mainnet Tip Accounts
const JITO_TIP_ACCOUNTS: [&str; 8] = [
    "96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5",
    "HFqU5x63VTqvQss8hp11i4wVV8bD44PvwucfZ2bU7gRe",
    "Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY",
    "ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1zt6iGPaS49",
    "DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh",
    "ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt",
    "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL",
    "3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT",
];

fn build_tip_tx(payer: &Keypair, blockhash: Hash, tip_lamports: u64, trial: usize) -> Result<Vec<u8>> {
    let tip_pubkey = Pubkey::from_str(JITO_TIP_ACCOUNTS[trial % JITO_TIP_ACCOUNTS.len()])?;
    // Distinct memo/self-transfer per trial prevents duplicate signature collisions
    let self_ix = system_instruction::transfer(&payer.pubkey(), &payer.pubkey(), (trial as u64) + 1);
    let tip_ix = system_instruction::transfer(&payer.pubkey(), &tip_pubkey, tip_lamports);
    let tx = Transaction::new_signed_with_payer(
        &[self_ix, tip_ix],
        Some(&payer.pubkey()),
        &[payer],
        blockhash,
    );
    Ok(bincode::serialize(&tx)?)
}

#[tokio::main]
async fn main() -> Result<()> {
    let api_key = env::var("SOLEXEC_API_KEY").context("Set SOLEXEC_API_KEY")?;
    let keypair_path = env::var("BURNER_KEYPAIR").context("Set BURNER_KEYPAIR (use a 0.01 SOL burner wallet)")?;
    let rpc_url = env::var("SOLANA_RPC_URL").unwrap_or_else(|_| "https://api.mainnet-beta.solana.com".into());
    let trials: usize = env::var("TRIALS").unwrap_or_else(|_| "5".into()).parse()?;
    let tip_lamports: u64 = env::var("TIP_LAMPORTS").unwrap_or_else(|_| "10000".into()).parse()?;
    let target_region = env::var("TARGET_REGION").unwrap_or_else(|_| "race".into());

    let payer = read_keypair_file(&keypair_path).map_err(|e| anyhow::anyhow!("Keypair error: {e}"))?;
    let rpc = RpcClient::new_with_commitment(rpc_url, CommitmentConfig::confirmed());
    let http = reqwest::Client::new();

    let tls = ClientTlsConfig::new().with_native_roots().domain_name("ny.solexec.xyz");
    let channel = Channel::from_static("https://ny.solexec.xyz:50051")
        .tls_config(tls)?
        .connect()
        .await
        .context("Failed to connect to SolExec NY gRPC")?;
    let mut solexec = ExecutionGatewayClient::new(channel);

    println!("Running {} paced A/B trials | Tip: {} lamports | Burner: {}\n", trials, tip_lamports, payer.pubkey());

    for i in 0..trials {
        let blockhash = rpc.get_latest_blockhash().await?;
        let sent_slot = rpc.get_slot().await?;

        // 1. Direct Jito JSON-RPC
        let jito_tx = build_tip_tx(&payer, blockhash, tip_lamports, i * 2)?;
        let jito_b58 = bs58::encode(&jito_tx).into_string();
        let t0 = Instant::now();
        let jito_res: serde_json::Value = http
            .post("https://mainnet.block-engine.jito.wtf/api/v1/bundles")
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "sendBundle", "params": [[jito_b58]] }))
            .send()
            .await?
            .json()
            .await?;
        let jito_ack_ms = t0.elapsed().as_secs_f64() * 1000.0;

        tokio::time::sleep(Duration::from_millis(1500)).await;

        // 2. SolExec Global Multi-Region gRPC
        let sol_tx = build_tip_tx(&payer, blockhash, tip_lamports, i * 2 + 1)?;
        let t1 = Instant::now();
        let resp = solexec
            .submit_bundle(BundleRequest {
                api_key: api_key.clone(),
                signed_transactions: vec![sol_tx],
                tip_lamports,
                target_region: target_region.clone(),
            })
            .await?
            .into_inner();
        let sol_ack_ms = t1.elapsed().as_secs_f64() * 1000.0;

        println!(
            "Trial #{:02} (slot {}) | Direct Jito ack: {:6.2}ms ({}) | SolExec ack: {:6.2}ms (internal: {}us, accepted: {}, id: {})",
            i + 1,
            sent_slot,
            jito_ack_ms,
            jito_res["result"].as_str().unwrap_or("err/429"),
            sol_ack_ms,
            resp.internal_latency_micros,
            resp.accepted,
            resp.bundle_id
        );

        tokio::time::sleep(Duration::from_millis(1500)).await;
    }

    Ok(())
}
