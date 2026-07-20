use hftapp::{BookUpdate, MomentumStrategy, PaperExecutor, Strategy};
use std::fs::File;
use std::io::{BufRead, BufReader};

fn main () {
    let file = File::open("market_data.jsonl").expect("failed to open market_data.jsonl");
    let reader = BufReader::new(file);

    let mut strategy = MomentumStrategy { last_mid: None };
    let mut executor = PaperExecutor {
        position: 0.0,
        entry_price: 0.0,
        realized_pnl: 0.0,
        halted: false,
    };

    let mut trade_count = 0;

    for line in reader.lines() {
        let line = line.expect("failed to read line");
        let update: BookUpdate = serde_json::from_str(&line).expect("failed to parse line");

        if let Some(signal) = strategy.on_update(&update) {
            if executor.on_signal(signal, &update) {
                trade_count += 1;
            }
        }
    }

    println!("trades={trade_count} final_pnl={:.2}", executor.realized_pnl);
}
