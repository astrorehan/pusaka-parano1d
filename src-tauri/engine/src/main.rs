//! Standalone reader and file adapter. Keep this binary usable without a webview.
#![forbid(unsafe_code)]
use clap::{Args, Parser, Subcommand};
use pusaka_engine::{
    api::{self, Failure},
    backup::{SavedShare, MAX_COPIES, MAX_RECORD_BYTES},
    contract::Record,
    drill::Drill,
    family,
    node::{Node, DEFAULT_PORT},
    plan::Plan,
    qr,
    recovery::{self, Kit, Unlocked, CARD_NAMES},
    scenario::Scenario,
    Error, PublicAddress, Result,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    name = "pusaka",
    version,
    about = "Practice family recovery and inheritance with disposable Parano1d wallets. Never use real funds."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Cards {
    /// Repeat for the owner and two different contacts. Use PNG or JPEG.
    #[arg(long = "card", required = true)]
    cards: Vec<PathBuf>,
    /// Repeat for each encrypted record.
    #[arg(long = "copy")]
    copies: Vec<PathBuf>,
}

#[derive(Subcommand)]
enum Command {
    /// Rehearse loss, recovery, a cancellation and a payout. No files written.
    Demo,
    /// Write a new disposable kit, print sheet and example case to a NEW folder.
    Issue { folder: PathBuf },
    /// Read cards and compare saved records with a separate observation.
    Recover {
        #[command(flatten)]
        inputs: Cards,
        /// Original addresses.json (optional).
        #[arg(long)]
        expect: Option<PathBuf>,
        /// Independent snapshot JSON (optional).
        #[arg(long)]
        snapshot: Option<PathBuf>,
    },
    /// Replace the card set and re-encrypt selected copies in a NEW folder.
    Reissue {
        folder: PathBuf,
        #[command(flatten)]
        inputs: Cards,
    },
    /// Seal an updated public record and its exact snapshot in a NEW file.
    Seal {
        #[arg(long = "card", required = true)]
        cards: Vec<PathBuf>,
        #[arg(long)]
        record: PathBuf,
        #[arg(long)]
        snapshot: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
    /// Read a saved record offline. This says nothing about its freshness.
    Open {
        #[arg(long = "card", required = true)]
        cards: Vec<PathBuf>,
        copy: PathBuf,
    },
    /// Check a recipient against the full public opening, offline.
    Inspect {
        record: PathBuf,
        #[arg(long)]
        recipient: PublicAddress,
    },
    /// Allocate deposits and assemble native Parano1d openings from a plan.
    Plan { plan: PathBuf },
    /// Export a Core-compatible custom_program definition for one opening.
    Definition { record: PathBuf },
    /// Process a block-ordered list of practice calls and show each outcome.
    Replay { scenario: PathBuf },
    /// Rebuild a recipient's public contract from a family QR image.
    Family {
        image: PathBuf,
        #[arg(long)]
        recipient: PublicAddress,
        /// Contract address obtained separately from the owner.
        #[arg(long)]
        commitment: Option<PublicAddress>,
        /// Hypothetical block for the review.
        #[arg(long)]
        height: u64,
    },
    /// Read node health or check one public record and optional instance.
    Node {
        #[arg(long,default_value_t=DEFAULT_PORT)]
        port: u16,
        #[arg(long)]
        record: Option<PathBuf>,
        #[arg(long, requires = "record")]
        snapshot: Option<PathBuf>,
    },
    /// Read one desktop API request from stdin. The reply may contain private cards.
    Request {
        #[arg(long,default_value_t=DEFAULT_PORT)]
        port: u16,
    },
}

fn bounded(reader: impl Read, max: usize) -> Result<Zeroizing<Vec<u8>>> {
    let mut bytes = Zeroizing::new(Vec::new());
    reader
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::File)?;
    if bytes.len() > max {
        return Err(Error::Format);
    }
    Ok(bytes)
}

fn read(path: &Path, max: usize) -> Result<Zeroizing<Vec<u8>>> {
    let file = File::open(path).map_err(|_| Error::File)?;
    if !file.metadata().map_err(|_| Error::File)?.is_file() {
        return Err(Error::File);
    }
    bounded(file, max)
}

fn decode<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let input = read(path, 256 * 1024)?;
    serde_json::from_slice(input.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&input))
        .map_err(|_| Error::Format)
}

fn encode(value: impl Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|_| Error::Format)
}

impl Cards {
    fn load(&self) -> Result<(Unlocked, Vec<String>)> {
        if self.cards.len() > 4 || self.copies.len() > MAX_COPIES {
            return Err(Error::Format);
        }
        let cards = self
            .cards
            .iter()
            .map(|p| qr::scan(&read(p, qr::MAX_IMAGE_BYTES)?))
            .collect::<Result<Vec<_>>>()?;
        let wallet = recovery::restore(&cards)?;
        let mut copies = Vec::new();
        for path in &self.copies {
            // An inaccessible, partial or oversized copy must not prevent
            // recovery from another store. Keep each original index.
            let data = read(path, MAX_RECORD_BYTES).ok();
            copies.push(
                data.as_ref()
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .unwrap_or("")
                    .trim()
                    .to_owned(),
            );
        }
        Ok((wallet, copies))
    }
}

struct Export(PathBuf);

impl Export {
    fn start(folder: &Path, kit: &Kit) -> Result<Self> {
        let dir = fs::DirBuilder::new();
        #[cfg(unix)]
        let dir = {
            use std::os::unix::fs::DirBuilderExt;
            let mut dir = dir;
            dir.mode(0o700);
            dir
        };
        dir.create(folder).map_err(|_| Error::File)?;
        let out = Self(folder.to_path_buf());
        out.put(".gitignore", b"*\n")?;
        for (i, name) in CARD_NAMES.iter().enumerate() {
            out.put(&format!("{name}.png"), &kit.png(i)?)?;
        }
        out.put("cards.pdf", &kit.print_sheet()?)?;
        out.json("addresses.json", &kit.wallet.identity())?;
        Ok(out)
    }

    fn put(&self, name: &str, data: &[u8]) -> Result<()> {
        Self::write_new(&self.0.join(name), data)
    }

    fn write_new(path: &Path, data: &[u8]) -> Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = options.open(path).map_err(|_| Error::File)?;
        f.write_all(data)
            .and_then(|()| f.sync_all())
            .map_err(|_| Error::File)?;
        drop(f);
        if read(path, data.len())?.as_slice() != data {
            return Err(Error::File);
        }
        Ok(())
    }

    fn json(&self, name: &str, item: &impl Serialize) -> Result<()> {
        self.put(
            name,
            &serde_json::to_vec_pretty(item).map_err(|_| Error::Format)?,
        )
    }

    fn finish(&self, kit: &Kit, count: usize) -> Result<Value> {
        // Recover from the exact files we just flushed, not in-memory originals.
        let decoded = CARD_NAMES.map(|r| self.0.join(format!("{r}.png")));
        let (recovered, _) = Cards {
            cards: decoded.into(),
            copies: vec![],
        }
        .load()?;
        if recovered.identity() != kit.wallet.identity() || recovered.id() != kit.wallet.id() {
            return Err(Error::Authentication);
        }
        let info = json!({
            "kit_id":kit.wallet.id(),"mode":"practice","cards_read_back":4,
            "copies":count,"warning":"Keep the cards separate. The PDF contains a complete set. Never send funds."
        });
        self.json("ready.json", &info)?;
        Ok(info)
    }
}

fn run(command: Command) -> Result<Value> {
    match command {
        Command::Demo => encode(Drill::run(&Kit::issue()?)?.summary),
        Command::Issue { folder } => {
            let kit = Kit::issue()?;
            let drill = Drill::run(&kit)?;
            let out = Export::start(&folder, &kit)?;
            out.json("plan.json", &drill.scenario.plan)?;
            out.json("scenario.json", &drill.scenario)?;
            out.json("previous.json", &drill.previous.record)?;
            out.json("family-1.json", &drill.updated.record)?;
            out.json("family-2.json", &drill.other.record)?;
            out.json(
                "family-1.core.json",
                &drill.updated.record.core_definition()?,
            )?;
            out.json("family-2.core.json", &drill.other.record.core_definition()?)?;
            out.put("family-1.png", &family::encode(&drill.updated)?)?;
            out.put("family-2.png", &family::encode(&drill.other)?)?;
            out.json("snapshot.json", &drill.updated.snapshot)?;
            out.json("second-snapshot.json", &drill.other.snapshot)?;
            out.json("rehearsal.json", &drill.summary)?;
            out.put("previous.pusaka", drill.old_copy.as_bytes())?;
            out.put("current.pusaka", drill.current_copy.as_bytes())?;
            out.put("second.pusaka", kit.wallet.seal(&drill.other)?.as_bytes())?;
            out.finish(&kit, 3)
        }
        Command::Recover {
            inputs,
            expect,
            snapshot,
        } => {
            let (wallet, copies) = inputs.load()?;
            let expected = expect.as_deref().map(decode).transpose()?;
            let observation = snapshot.as_deref().map(decode).transpose()?;
            encode(wallet.check_copies(expected, &copies, observation.as_ref())?)
        }
        Command::Reissue { inputs, folder } => {
            let (wallet, copies) = inputs.load()?;
            let kit = wallet.reissue()?;
            let fresh = copies
                .iter()
                .map(|copy| kit.wallet.seal(&wallet.open(copy)?))
                .collect::<Result<Vec<_>>>()?;
            let out = Export::start(&folder, &kit)?;
            for (i, data) in fresh.iter().enumerate() {
                out.put(&format!("copy-{}.pusaka", i + 1), data.as_bytes())?;
            }
            out.finish(&kit, fresh.len())
        }
        Command::Seal {
            cards,
            record,
            snapshot,
            output,
        } => {
            let (wallet, _) = Cards {
                cards,
                copies: vec![],
            }
            .load()?;
            let share = SavedShare {
                record: decode(&record)?,
                snapshot: decode(&snapshot)?,
            };
            let encrypted = wallet.seal(&share)?;
            Export::write_new(&output, encrypted.as_bytes())?;
            if wallet.open(&encrypted)? != share {
                return Err(Error::Authentication);
            }
            Ok(json!({"saved":true,"kit_id":wallet.id(),"address":share.record.address}))
        }
        Command::Open { cards, copy } => {
            let (wallet, copies) = Cards {
                cards,
                copies: vec![copy],
            }
            .load()?;
            Ok(json!({"source":"offline","share":wallet.open(&copies[0])?}))
        }
        Command::Inspect { record, recipient } => api::inspect(&decode(&record)?, recipient),
        Command::Plan { plan } => encode(decode::<Plan>(&plan)?.allocate()?),
        Command::Definition { record } => decode::<Record>(&record)?.core_definition(),
        Command::Replay { scenario } => encode(decode::<Scenario>(&scenario)?.replay()?),
        Command::Family {
            image,
            recipient,
            commitment,
            height,
        } => encode(family::read(
            &read(&image, qr::MAX_IMAGE_BYTES)?,
            recipient,
            commitment,
            height,
        )?),
        Command::Node {
            port,
            record,
            snapshot,
        } => {
            let node = Node::local(port)?;
            match record {
                Some(path) => {
                    let state = snapshot.as_deref().map(decode).transpose()?;
                    encode(node.inspect(&decode(&path)?, state.as_ref())?)
                }
                None => encode(node.health()?),
            }
        }
        Command::Request { port } => {
            let bytes = bounded(io::stdin().lock(), api::MAX_REQUEST_BYTES)?;
            let text = std::str::from_utf8(&bytes).map_err(|_| Error::Format)?;
            api::execute(text.trim_start_matches('\u{FEFF}'), port)
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(data) => {
            let mut stdout = io::stdout().lock();
            if serde_json::to_writer_pretty(&mut stdout, &data).is_err()
                || writeln!(stdout).is_err()
            {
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
