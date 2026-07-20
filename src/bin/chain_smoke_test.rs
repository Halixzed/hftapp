use hftapp::chain::ChainClient;
use hftapp::Signal;
use std::env;

/// Exercises ChainClient against a running validator without needing a live
/// Binance connection — useful for verifying the on-chain wiring in isolation.
/// Usage: RELAYER_KEYPAIR_PATH=... RPC_URL=http://localhost:8899 cargo run --bin chain_smoke_test
fn main() {
    let keypair_path =
        env::var("RELAYER_KEYPAIR_PATH").expect("RELAYER_KEYPAIR_PATH must be set");
    let rpc_url = env::var("RPC_URL").unwrap_or_else(|_| "http://localhost:8899".to_string());

    let client = ChainClient::new(&rpc_url, &keypair_path);
    client.ensure_strategy_initialized("BTCUSDT");

    client.record_trade(&Signal::Buy, 100.0);
    client.record_trade(&Signal::Sell, 90.0);
    client.record_trade(&Signal::Buy, 95.0);

    println!("smoke test complete");
}
