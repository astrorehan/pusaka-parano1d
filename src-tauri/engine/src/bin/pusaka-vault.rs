//! Offline only. Never print wallet material, card contents or file paths.
#![forbid(unsafe_code)]
use clap::{Parser, Subcommand};
use pusaka_engine::{api::Failure, recovery::vault, Error, PublicAddress, Result};
use serde_json::{json, Value};
use std::{
    io::{self, IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    version,
    about = "Offline Core pilot recovery. Use a trusted, disconnected computer with private storage. Stop Core first."
)]
struct Cli {
    /// The Core address at key index 0, obtained independently.
    #[arg(long)]
    expect: PublicAddress,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read one Core wallet.key and create four separate recovery cards.
    Protect {
        key: PathBuf,
        /// Give four NEW folder paths in order. Owner, contact 1, contact 2, contact 3.
        #[arg(num_args = 4, required = true)]
        folders: Vec<PathBuf>,
    },
    /// Check the owner and two contact cards. Do not write a wallet.
    Verify {
        #[arg(num_args=3..=4,required=true)]
        cards: Vec<PathBuf>,
    },
    /// Write wallet.key to a new private Core data directory.
    Recover {
        destination: PathBuf,
        #[arg(num_args=3..=4,required=true)]
        cards: Vec<PathBuf>,
    },
}

fn approve(action: &str) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() || !io::stderr().is_terminal() {
        return Err(Error::Action(
            "Run the offline vault in an interactive terminal.",
        ));
    }
    eprintln!("Use a disconnected, trusted device. Keep the original Core backup.");
    eprintln!(
        "A full card set or a restored wallet.key can spend all funds. Never share these files."
    );
    eprintln!("Type {action} to continue. Press Enter to cancel.");
    let mut response = String::new();
    io::stdin()
        .read_line(&mut response)
        .map_err(|_| Error::File)?;
    if response.trim_end() != action {
        return Err(Error::Action("Cancelled."));
    }
    Ok(())
}

fn run(cli: Cli) -> Result<Value> {
    let expected = cli.expect;
    let (state, id) = match cli.command {
        Command::Protect { key, folders } => {
            let folders = folders.try_into().map_err(|_| Error::Format)?;
            approve("PROTECT")?;
            (
                "checked_three_pairs",
                vault::protect(&key, expected, &folders)?,
            )
        }
        Command::Verify { cards } => ("index_zero_matches", vault::verify(&cards, expected)?),
        Command::Recover { destination, cards } => {
            approve("RESTORE")?;
            (
                "restored_and_checked",
                vault::recover(&cards, expected, &destination)?,
            )
        }
    };
    Ok(json!({"state":state,"kit_id":id,"index_zero":expected,"contract_history_restored":false}))
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(data) => {
            let mut out = io::stdout().lock();
            if serde_json::to_writer_pretty(&mut out, &data).is_err() || writeln!(out).is_err() {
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
