use futures_util::StreamExt;
use serde::Deserialize;
use std::env;
use std::fs::OpenOptions;
use std::io::Write;
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use hftapp::chain::ChainClient;
use hftapp::{BookUpdate, MomentumStrategy, PaperExecutor, Signal, Strategy};

const SYMBOL: &str = "BTCUSDT";

#[derive(Debug, Deserialize)]
struct DepthUpdate {
    bids: Vec<(String, String)>,
    asks: Vec<(String, String)>,
}


async fn run_market_data(tx: mpsc::Sender<BookUpdate>) {
    let mut log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open("market_data.jsonl")
        .expect("failed to open log file");

    let url = "wss://stream.binance.com:9443/ws/btcusdt@depth20@100ms";
    let (ws_stream, _response) = connect_async(url).await.expect("failed to connect");
    println!("Connected to {}", url);

    let (_write, mut read) = ws_stream.split();

    while let Some(msg) = read.next().await {
        match msg {
            Ok(Message::Text(text)) => match serde_json::from_str::<DepthUpdate>(&text) {
                Ok(depth) => {
                    if let (Some(best_bid), Some(best_ask)) =
                        (depth.bids.first(), depth.asks.first())
                    {
                        let update = BookUpdate {
                            best_bid: best_bid.0.parse().unwrap(),
                            best_ask: best_ask.0.parse().unwrap(),
                        };
                        if let Ok(line) = serde_json::to_string(&update) {
                            let _ = writeln!(log_file, "{line}");
                        }
                        if tx.send(update).await.is_err() {
                            break;
                        }
                    }
                }
                Err(e) => eprintln!("parse error: {e}"),
            },
            Ok(_) => {}
            Err(e) => {
                eprintln!("error: {e}");
                break;
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let (tx, mut rx) = mpsc::channel(100);

    tokio::spawn(run_market_data(tx));

    let chain = match env::var("RELAYER_KEYPAIR_PATH") {
        Ok(keypair_path) => {
            let rpc_url =
                env::var("RPC_URL").unwrap_or_else(|_| "http://localhost:8899".to_string());
            let client = ChainClient::new(&rpc_url, &keypair_path);
            client.ensure_strategy_initialized(SYMBOL);
            Some(client)
        }
        Err(_) => {
            println!(
                "RELAYER_KEYPAIR_PATH not set — running paper-only, trades will not be recorded on-chain"
            );
            None
        }
    };

    let mut strategy = MomentumStrategy { last_mid: None };
    let mut executor = PaperExecutor {
        position: 0.0,
        entry_price: 0.0,
        realized_pnl: 0.0,
        halted: false,
    };

    while let Some(update) = rx.recv().await {
        if let Some(signal) = strategy.on_update(&update) {
            let price = match signal {
                Signal::Buy => update.best_ask,
                Signal::Sell => update.best_bid,
            };
            if executor.on_signal(signal, &update) {
                if let Some(client) = &chain {
                    client.record_trade(&signal, price);
                }
            }
        }
    }
}