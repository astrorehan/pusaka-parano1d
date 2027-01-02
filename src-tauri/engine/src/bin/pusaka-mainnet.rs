//! Standalone pilot. No transaction path is registered with the webview.
#![forbid(unsafe_code)]
use clap::{Parser, Subcommand};
use pusaka_engine::{
    api::Failure,
    node::{
        mainnet::{Case, Mainnet, Operation},
        MAX_RECEIPT_HEX,
    },
    Error, Result,
};
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::PathBuf,
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    version,
    about = "Parano1d mainnet pilot. Core controls real NOID. Keep a separate, backed-up pilot wallet."
)]
struct Cli {
    /// Local owner or acting Core node.
    #[arg(long, global = true, default_value_t = 19601)]
    port: u16,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check genesis, active protocol, tip freshness, peers and current fees.
    Health,
    /// Estimate the two 0.2 NOID cases at the current relay minimum.
    Budget,
    /// Show active address, spendable balance and locally generated addresses.
    Wallet,
    /// Save one new opening with addresses from the designated Core wallets.
    Prepare {
        folder: PathBuf,
        /// Local family Core port. Omit for a single-wallet pilot.
        #[arg(long)]
        family_port: Option<u16>,
        #[arg(long)]
        recipient_index: u32,
        #[arg(long)]
        action_index: u32,
        #[arg(long, default_value_t = 200_000)]
        amount_micronoid: u64,
        /// Require one input and no change at the live one-output fee. Fail if unavailable.
        #[arg(long)]
        exact_funding: bool,
        #[arg(long, default_value_t = 60)]
        handover_in: u64,
        /// Rolling notice only. Inactivity delay after an owner check-in. Default 75.
        #[arg(long, conflicts_with = "request_window_blocks")]
        idle_blocks: Option<u64>,
        /// Fixed notice only. Allow requests for this many blocks from handover.
        /// No owner check-in. The final request block starts the minimum review.
        #[arg(long)]
        request_window_blocks: Option<u32>,
        #[arg(long, default_value_t = 40)]
        review_blocks: u64,
    },
    /// Compare saved progress with current State. Never sends funds.
    Status { folder: PathBuf },
    /// Ask the local Core wallet to retain this public opening and future receipts.
    Watch { folder: PathBuf },
    /// Archive a missed height-bound call after finality and an exact live-input check.
    RetireExpired { folder: PathBuf },
    /// Review one transaction. Only --submit opens the interactive approval prompt.
    Review {
        folder: PathBuf,
        #[arg(value_enum)]
        operation: Operation,
        /// Local family Core port for funding. Use --port for the acting wallet.
        #[arg(long)]
        family_port: Option<u16>,
        /// Request a real mainnet transaction after terminal approval.
        #[arg(long)]
        submit: bool,
    },
    /// Verify a pending transaction and save its receipt and exact successor.
    Confirm {
        folder: PathBuf,
        /// Recover an unknown funding TXID from the Core wallet history.
        #[arg(long)]
        txid: Option<String>,
        /// Optional Core receipt in hex. Otherwise export from the node.
        #[arg(long)]
        receipt: Option<PathBuf>,
    },
    /// Verify all receipts on a synced node and reconcile all payments.
    Audit { folder: PathBuf },
    /// Summarize a closed, audited case after 18 confirmations.
    Report {
        folder: PathBuf,
        /// Include linkable transaction IDs, block heights and block hashes.
        #[arg(long)]
        include_ids: bool,
    },
    /// Export a read-back checked family QR for a live, verified successor.
    Family { folder: PathBuf, output: PathBuf },
}

fn run(cli: Cli) -> Result<Value> {
    let node = Mainnet::local(cli.port)?;
    match cli.command {
        Command::Health => Ok(json!(node.profile()?)),
        Command::Budget => node.profile()?.budget(),
        Command::Wallet => Ok(json!(node.wallet()?)),
        Command::Prepare {
            folder,
            family_port,
            recipient_index,
            action_index,
            amount_micronoid,
            exact_funding,
            handover_in,
            idle_blocks,
            request_window_blocks,
            review_blocks,
        } => {
            let family = Mainnet::local(family_port.unwrap_or(cli.port))?;
            let idle = idle_blocks.unwrap_or(if request_window_blocks.is_some() {
                0
            } else {
                75
            });
            let mut pilot = node.prepare_with_window(
                &family,
                recipient_index,
                action_index,
                amount_micronoid,
                [handover_in, idle, review_blocks],
                request_window_blocks,
            )?;
            pilot.exact_funding = exact_funding;
            Case::create(&folder, &pilot)?;
            Ok(
                json!({"state":"prepared","opening":pilot.initial.address,"terms":pilot.initial.terms,"exact_funding":pilot.exact_funding,
                "deposit_micronoid":pilot.deposit_micronoid.to_string(),"sent":false}),
            )
        }
        Command::Status { folder } => Case::open(&folder)?.status(&node),
        Command::Watch { folder } => Case::open(&folder)?.watch(&node),
        Command::RetireExpired { folder } => Case::open(&folder)?.retire_expired(&node),
        Command::Review {
            folder,
            operation,
            family_port,
            submit,
        } => {
            let family = Mainnet::local(family_port.unwrap_or(cli.port))?;
            let case = Case::open(&folder)?;
            if submit {
                case.submit(&node, &family, operation)
            } else {
                let quote = case.review(&node, &family, operation)?;
                Ok(json!({"state":"review_only","summary":quote.summary(),"quote":quote}))
            }
        }
        Command::Confirm {
            folder,
            txid,
            receipt,
        } => {
            let data = if let Some(path) = receipt {
                let mut text = String::new();
                File::open(path)
                    .map_err(|_| Error::File)?
                    .take(MAX_RECEIPT_HEX as u64 + 3)
                    .read_to_string(&mut text)
                    .map_err(|_| Error::File)?;
                if text.len() > MAX_RECEIPT_HEX + 2 {
                    return Err(Error::Format);
                }
                Some(text.trim().to_owned())
            } else {
                None
            };
            Case::open(&folder)?.confirm(&node, txid, data)
        }
        Command::Audit { folder } => Case::open(&folder)?.audit(&node),
        Command::Report {
            folder,
            include_ids,
        } => Case::open(&folder)?.report(&node, include_ids),
        Command::Family { folder, output } => Case::open(&folder)?.export_family(&node, &output),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(result) => {
            let mut out = io::stdout().lock();
            if serde_json::to_writer_pretty(&mut out, &result).is_err() || writeln!(out).is_err() {
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            let _ = serde_json::to_writer(io::stderr().lock(), &Failure::from(err));
            eprintln!();
            ExitCode::FAILURE
        }
    }
}
