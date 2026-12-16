# SolExec Solana gRPC Gateway SDK

Non-custodial, TLS-encrypted gRPC transaction routing gateway hosted in New York (`ny.solexec.xyz:50051`) for low-latency multi-region submission across 6 endpoints (`ny`, `slc`, `amsterdam`, `frankfurt`, `tokyo`, `global`, or concurrent `race` fan-out).

- **Self-Serve API Keys & Fixed SOL Plans:** [https://solexec.xyz](https://solexec.xyz)
- **Support:** `support@solexec.xyz`

## Architecture & Security Model

- **Endpoint:** `https://ny.solexec.xyz:50051` (TLS 1.3 via Let's Encrypt / WebPKI)
- **Non-Custodial:** Clients sign all Solana transactions locally. Private keys never leave your infrastructure; only raw signed transaction wire bytes are transmitted over gRPC.
- **Tip Requirement:** Include a transfer of at least 1,000 lamports (10,000+ recommended) to a compatible mainnet tip account inside your bundle payload.

## Dedicated Throughput Tiers (Fixed 30-Day SOL Plans)

| Plan | Rate Cap | Routing | 30-Day Price |
| :--- | :--- | :--- | :--- |
| **Starter** | 50 req/s | 6-region Jito-compatible block engine routing | **2.5 SOL** |
| **Pro** | 150 req/s | 6-region multi-endpoint dispatch + burst headroom | **5.0 SOL** |
| **Enterprise** | 500 req/s | High-concurrency multi-service production routing | **8.5 SOL** |

## Protobuf Contract (`proto/execution_gateway.proto`)

    syntax = "proto3";

    package execution_gateway;

    service ExecutionGateway {
      // Clients submit pre-signed raw transaction payloads for low-latency multi-region gRPC dispatch
      rpc SubmitBundle (BundleRequest) returns (BundleResponse);
    }

    message BundleRequest {
      string api_key = 1;
      repeated bytes signed_transactions = 2;
      uint64 tip_lamports = 3;
      string target_region = 4; // "race" (6-region fan-out) or "ny", "slc", "amsterdam", "frankfurt", "tokyo", "global"
    }

    message BundleResponse {
      bool accepted = 1;
      string bundle_id = 2;
      uint64 internal_latency_micros = 3;
      string status_message = 4;
    }

## Rust Client Example (`tonic` + `webpki-roots`)

    use std::time::Duration;
    use tonic::transport::{Channel, ClientTlsConfig};
    use pb::execution_gateway_client::ExecutionGatewayClient;
    use pb::BundleRequest;

    pub mod pb {
        tonic::include_proto!("execution_gateway");
    }

    #[tokio::main]
    async fn main() -> Result<(), Box<dyn std::error::Error>> {
        let _ = rustls::crypto::ring::default_provider().install_default();

        let tls = ClientTlsConfig::new()
            .with_webpki_roots()
            .domain_name("ny.solexec.xyz");

        let channel = Channel::from_static("https://ny.solexec.xyz:50051")
            .tls_config(tls)?
            .tcp_nodelay(true)
            .http2_keep_alive_interval(Duration::from_secs(15))
            .keep_alive_while_idle(true)
            .connect()
            .await?;

        let mut client = ExecutionGatewayClient::new(channel);

        // Replace with raw bincode-serialized wire bytes of your locally signed Solana transaction(s)
        let signed_tx_wire_bytes: Vec<u8> = vec![];

        let response = client
            .submit_bundle(BundleRequest {
                api_key: "YOUR_SOLEXEC_API_KEY".to_string(),
                signed_transactions: vec![signed_tx_wire_bytes],
                tip_lamports: 10_000,
                target_region: "race".to_string(),
            })
            .await?
            .into_inner();

        println!(
            "accepted={} bundle_id={} gateway_micros={} status={}",
            response.accepted,
            response.bundle_id,
            response.internal_latency_micros,
            response.status_message
        );
        Ok(())
    }

## Python Client Example (`grpcio`)

    import grpc
    import execution_gateway_pb2 as pb
    import execution_gateway_pb2_grpc as pb_grpc

    credentials = grpc.ssl_channel_credentials()
    channel = grpc.secure_channel("ny.solexec.xyz:50051", credentials)
    stub = pb_grpc.ExecutionGatewayStub(channel)

    # Raw serialized bytes of locally signed Solana transaction(s)
    signed_tx_wire_bytes = b""

    response = stub.SubmitBundle(
        pb.BundleRequest(
            api_key="YOUR_SOLEXEC_API_KEY",
            signed_transactions=[signed_tx_wire_bytes],
            tip_lamports=10_000,
            target_region="race",
        ),
        timeout=2.0,
    )

    print(
        f"accepted={response.accepted} bundle_id={response.bundle_id} "
        f"gateway_micros={response.internal_latency_micros} status={response.status_message}"
    )

## Standalone A/B Latency Benchmark (`benchmark/`)

Test SolExec's global multi-region gRPC dispatch against standard JSON-RPC submission using a throwaway burner wallet (`0.005–0.01 SOL`):

    cd benchmark
    solana-keygen new --no-bip39-passphrase -o /tmp/burner.json
    SOLEXEC_API_KEY="YOUR_SOLEXEC_API_KEY" \
    BURNER_KEYPAIR="/tmp/burner.json" \
    TRIALS=5 \
    TIP_LAMPORTS=10000 \
    cargo run --release

- **Paced & Safe:** Alternates distinct signed tip transactions with a 1.5s interval to avoid duplicate-signature collisions and `429` bursts.
- **Strictly Non-Custodial:** Signs locally via `solana-sdk`; private keys never leave your machine.

## Production gRPC Integration Best Practices

- **Reuse a Single `Channel` (`ExecutionGatewayClient` is cheap to `.clone()`):** Never open a new TLS 1.3 handshake per request. Build one `Channel` at startup with `.tcp_nodelay(true)`, `.http2_keep_alive_interval(Duration::from_secs(15))`, and `.keep_alive_while_idle(true)` so HTTP/2 streams stay warm between bursts.
- **Concurrent Fan-Out:** Clone `ExecutionGatewayClient<Channel>` across `tokio::spawn` tasks to multiplex concurrent `SubmitBundle` calls over a single HTTP/2 connection.
- **gRPC Status Codes:**
  - `UNAUTHENTICATED`: Missing, invalid, or expired `api_key`.
  - `RESOURCE_EXHAUSTED`: Exceeded subscribed tier rate cap (`50 req/s` Starter, `150 req/s` Pro, `500 req/s` Enterprise).
  - `INVALID_ARGUMENT`: Empty `signed_transactions` payload or unsupported `target_region`.

## Operator & Legal Disclosures

- **Operator:** SolExec Infrastructure · Philadelphia, PA, United States · Support: `support@solexec.xyz`
- **Policies:** [Terms of Service & Billing Policy](https://solexec.xyz/terms) · [Privacy Policy](https://solexec.xyz/privacy)
- **Non-Affiliation Disclaimer:** SolExec is an independent software infrastructure provider and is not affiliated with, endorsed by, or sponsored by the Solana Foundation, Solana Labs, or Jito Labs.
