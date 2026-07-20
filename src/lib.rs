use serde::{Deserialize, Serialize};

pub mod chain;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookUpdate {
    pub best_bid: f64,
    pub best_ask: f64,
}

#[derive(Debug, Clone, Copy)]
pub enum Signal {
    Buy,
    Sell,
}

pub trait Strategy {
    fn on_update(&mut self, update: &BookUpdate) -> Option<Signal>;
}

pub struct MomentumStrategy {
    pub last_mid: Option<f64>,
}

impl Strategy for MomentumStrategy {
    fn on_update(&mut self, update: &BookUpdate) -> Option<Signal> {
        const THRESHOLD: f64 = 5.0;
        let mid = (update.best_bid + update.best_ask) / 2.0;
        let signal = match self.last_mid {
            Some(prev) if mid > prev + THRESHOLD => Some(Signal::Buy),
            Some(prev) if mid < prev - THRESHOLD => Some(Signal::Sell),
            _ => None,
        };
        self.last_mid = Some(mid);
        signal
    }
}

pub struct PaperExecutor {
    pub position: f64,
    pub entry_price: f64,
    pub realized_pnl: f64,
    pub halted: bool,
}

impl PaperExecutor {
    const MAX_LOSS: f64 = -200.0;

    pub fn on_signal(&mut self, signal: Signal, update: &BookUpdate) -> bool {
        if self.halted {
            return false;
        };

        let target_position = match signal {
            Signal::Buy => 1.0,
            Signal::Sell => -1.0,
        };

        if target_position != self.position {
            if self.position != 0.0 {
                let exit_price = if self.position > 0.0 { update.best_bid } else { update.best_ask };
                self.realized_pnl += self.position * (exit_price - self.entry_price);
            }
            self.entry_price = if target_position > 0.0 { update.best_ask } else { update.best_bid };
            self.position = target_position;
            println!(
                "Executed {:?} at price {:.2}, new position: {:.2}, realized PnL: {:.2}",
                signal, self.entry_price, self.position, self.realized_pnl
            );

            if self.realized_pnl < Self::MAX_LOSS {
                self.halted = true;
                println!("KILL SWITCH: realized_pnl {:.2} breached max loss {:.2} — halting", self.realized_pnl, Self::MAX_LOSS);
                
            }

            return true;
        }

        false
    }
}



