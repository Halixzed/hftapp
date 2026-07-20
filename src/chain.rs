use sha2::{Digest, Sha256};
use solana_client::rpc_client::RpcClient;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::{read_keypair_file, Keypair};
use solana_message::Message;
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::Transaction;

use crate::Signal;

const PROGRAM_ID: &str = "78XMkvx7ymed6JWb5F7QNDoCfS6XwFR5QH7UEroxCpCc";
const STRATEGY_SEED: &[u8] = b"strategy";

/// Anchor instruction discriminators are the first 8 bytes of
/// sha256("global:<snake_case_instruction_name>") — this lets a plain Solana
/// client submit instructions to an Anchor program without depending on its
/// generated Rust types.
fn discriminator(namespace_name: &str) -> [u8; 8] {
    let hash = Sha256::digest(namespace_name.as_bytes());
    let mut out = [0u8; 8];
    out.copy_from_slice(&hash[..8]);
    out
}

fn encode_string(s: &str) -> Vec<u8> {
    let mut out = (s.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(s.as_bytes());
    out
}

pub struct ChainClient {
    rpc: RpcClient,
    payer: Keypair,
    program_id: Pubkey,
    strategy_pda: Pubkey,
}

impl ChainClient {
    pub fn new(rpc_url: &str, keypair_path: &str) -> Self {
        let payer = read_keypair_file(keypair_path).expect("failed to read relayer keypair");
        let program_id: Pubkey = PROGRAM_ID.parse().expect("invalid program id");
        let (strategy_pda, _bump) =
            Pubkey::find_program_address(&[STRATEGY_SEED, payer.pubkey().as_ref()], &program_id);
        let rpc = RpcClient::new(rpc_url.to_string());
        Self {
            rpc,
            payer,
            program_id,
            strategy_pda,
        }
    }

    pub fn ensure_strategy_initialized(&self, symbol: &str) {
        if self.rpc.get_account(&self.strategy_pda).is_ok() {
            return;
        }

        let mut data = discriminator("global:initialize_strategy").to_vec();
        data.extend(encode_string(symbol));

        // The System Program's address is the all-zero pubkey, so
        // Pubkey::default() *is* the system program ID — no extra crate needed.
        let ix = Instruction {
            program_id: self.program_id,
            accounts: vec![
                AccountMeta::new(self.payer.pubkey(), true),
                AccountMeta::new(self.strategy_pda, false),
                AccountMeta::new_readonly(Pubkey::default(), false),
            ],
            data,
        };

        self.send(ix, "initialize_strategy");
    }

    pub fn record_trade(&self, signal: &Signal, price: f64) {
        let signal_byte: u8 = match signal {
            Signal::Buy => 0,
            Signal::Sell => 1,
        };
        let price_micros = (price * 1_000_000.0).round() as u64;

        let mut data = discriminator("global:record_trade").to_vec();
        data.push(signal_byte);
        data.extend(price_micros.to_le_bytes());

        let ix = Instruction {
            program_id: self.program_id,
            accounts: vec![
                AccountMeta::new(self.strategy_pda, false),
                AccountMeta::new_readonly(self.payer.pubkey(), true),
            ],
            data,
        };

        self.send(ix, "record_trade");
    }

    fn send(&self, ix: Instruction, label: &str) {
        let blockhash = match self.rpc.get_latest_blockhash() {
            Ok(hash) => hash,
            Err(e) => {
                eprintln!("chain: failed to fetch blockhash for {label}: {e}");
                return;
            }
        };
        let message = Message::new(&[ix], Some(&self.payer.pubkey()));
        let tx = Transaction::new(&[&self.payer], message, blockhash);
        match self.rpc.send_and_confirm_transaction(&tx) {
            Ok(sig) => println!("chain: {label} confirmed: {sig}"),
            Err(e) => eprintln!("chain: {label} failed: {e}"),
        }
    }
}
