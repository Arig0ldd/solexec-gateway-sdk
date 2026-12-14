
## Production gRPC Integration Best Practices

- **Reuse a Single `Channel` (`ExecutionGatewayClient` is cheap to `.clone()`):** Never open a new TLS 1.3 handshake per bundle. Build one `Channel` at startup with `.tcp_nodelay(true)`, `.http2_keep_alive_interval(Duration::from_secs(15))`, and `.keep_alive_while_idle(true)` so HTTP/2 streams stay warm between bursts.
- **Concurrent Fan-Out:** Clone `ExecutionGatewayClient<Channel>` across `tokio::spawn` tasks to multiplex concurrent `SubmitBundle` calls over a single HTTP/2 connection.
- **gRPC Status Codes:**
  - `UNAUTHENTICATED`: Missing, invalid, or expired `api_key`.
  - `RESOURCE_EXHAUSTED`: Exceeded subscribed tier rate cap (`50 req/s` Starter, `150 req/s` Pro, `500 req/s` Enterprise).
  - `INVALID_ARGUMENT`: Empty `signed_transactions` payload or unsupported `target_region`.

## Operator & Legal Disclosures

- **Operator:** SolExec Infrastructure — Operated by Joshua Yitna (Philadelphia, PA, United States) · Support: `joshuayitna@gmail.com`
- **Policies:** [Terms of Service & Billing Policy](https://solexec.xyz/terms) · [Privacy Policy](https://solexec.xyz/privacy)
- **Non-Affiliation Disclaimer:** SolExec is an independent software infrastructure provider and is not affiliated with, endorsed by, or sponsored by the Solana Foundation, Solana Labs, or Jito Labs.
