//! One directory per independently funded share. A durable intent precedes
//! every wallet call. If the connection fails, the case only accepts evidence.
use super::{
    digest, evidence::Evidence, review::Admission, Location, Mainnet, Operation, Pilot, Quote,
};
use crate::{backup::SavedShare, family, node::Finding, Error, Result};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
};

const LIMIT: usize = super::super::MAX_RECEIPT_HEX + 32768;
const MAX_STEPS: usize = 256;
const BLOCKS_AFTER_MISSED_CALL: u64 = 18;
#[cfg(test)]
mod tests;
const PENDING: Error = Error::Action(
    "A submission is unresolved. Read status and follow pending.next_step. Do not send again.",
);

fn retirement_height(q: &Quote) -> Result<Option<u64>> {
    match q.operation {
        Operation::CheckIn | Operation::Request | Operation::Collect => q
            .next_height
            .checked_add(BLOCKS_AFTER_MISSED_CALL)
            .map(Some)
            .ok_or(Error::Overflow),
        Operation::Fund | Operation::Withdraw | Operation::Cancel | Operation::ReturnReserve => {
            Ok(None)
        }
    }
}

fn load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let f = File::open(path).map_err(|_| Error::File)?;
    if !f.metadata().map_err(|_| Error::File)?.is_file() {
        return Err(Error::File);
    }
    let mut data = Vec::new();
    f.take(LIMIT as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| Error::File)?;
    if data.len() > LIMIT {
        return Err(Error::Format);
    }
    serde_json::from_slice(&data).map_err(|_| Error::Format)
}

// Publish a fully flushed file without replacing an earlier writer's record.
fn publish(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or(Error::File)?;
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| Error::Entropy)?;
    let tmp = parent.join(format!(".{}.tmp", hex::encode(random)));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&tmp).map_err(|_| Error::File)?;
    let write = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = write.and_then(|_| fs::hard_link(&tmp, path));
    let _ = fs::remove_file(&tmp);
    result.map_err(|_| Error::File)?;
    #[cfg(unix)]
    File::open(parent)
        .and_then(|f| f.sync_all())
        .map_err(|_| Error::File)?;
    Ok(())
}

fn save(path: &Path, item: &impl Serialize) -> Result<()> {
    let data = serde_json::to_vec_pretty(item).map_err(|_| Error::Format)?;
    if data.len() > LIMIT {
        return Err(Error::Format);
    }
    publish(path, &data)
}

struct Step {
    quote: Quote,
    admission: Admission,
    evidence: Evidence,
}

pub struct Case {
    root: PathBuf,
    pilot: Pilot,
    history: Vec<Step>,
    pending: Option<(Quote, Option<Admission>)>,
    _lock: File,
}

impl Case {
    pub fn create(root: &Path, pilot: &Pilot) -> Result<()> {
        pilot.validate()?;
        let dir = fs::DirBuilder::new();
        #[cfg(unix)]
        let dir = {
            use std::os::unix::fs::DirBuilderExt;
            let mut dir = dir;
            dir.mode(0o700);
            dir
        };
        dir.create(root).map_err(|_| Error::File)?;
        publish(&root.join(".gitignore"), b"*\n")?;
        save(&root.join("pilot.json"), pilot)?;
        if Self::open(root)?.pilot != *pilot {
            return Err(Error::File);
        }
        Ok(())
    }

    pub fn open(root: &Path) -> Result<Self> {
        let path = root.join("pilot.json");
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join(".case.lock"))
            .map_err(|_| Error::File)?;
        lock.try_lock()
            .map_err(|_| Error::Action("Another process is using this case."))?;
        let pilot: Pilot = load(&path)?;
        pilot.validate()?;
        let mut case = Self {
            root: root.to_owned(),
            pilot,
            history: vec![],
            pending: None,
            _lock: lock,
        };
        // An absent middle record cannot make the directory look unused.
        let mut latest = 0;
        for entry in fs::read_dir(root).map_err(|_| Error::File)? {
            let name = entry.map_err(|_| Error::File)?.file_name();
            let name = name.to_string_lossy();
            if let Some((number, "intent.json" | "sent.json" | "proof.json")) = name.split_once('-')
            {
                let n = number.parse::<usize>().map_err(|_| Error::Format)?;
                if n == 0 || n > MAX_STEPS || number != format!("{n:04}") {
                    return Err(Error::Format);
                }
                latest = latest.max(n);
            }
        }
        for step in 1..=latest {
            if case.closed() {
                return Err(Error::Format);
            }
            let quote: Quote = load(&case.path("intent"))?;
            let next = quote.validate_against(&case.pilot, case.current())?;
            let file = case.path("sent");
            let admission: Option<Admission> = if file.try_exists().map_err(|_| Error::File)? {
                let a: Admission = load(&file)?;
                if !digest(&a.txid) || quote.expected_txid.as_ref().is_some_and(|id| *id != a.txid)
                {
                    return Err(Error::Format);
                }
                Some(a)
            } else {
                None
            };
            let file = case.path("proof");
            if !file.try_exists().map_err(|_| Error::File)? {
                if step != latest {
                    return Err(Error::Format);
                }
                case.pending = Some((quote, admission));
                break;
            }
            let evidence: Evidence = load(&file)?;
            let admission = admission.ok_or(Error::Format)?;
            if admission.txid != evidence.txid
                || !digest(&evidence.block_hash)
                || evidence.height < quote.next_height
                || (step > 1 && next.is_some() && evidence.height != quote.next_height)
                || evidence.live_at_confirmation.as_ref().map(|s| &s.record) != next.as_ref()
            {
                return Err(Error::Format);
            }
            if let Some(s) = &evidence.live_at_confirmation {
                s.validate()?;
                if s.snapshot.amount_micronoid != quote.retained_micronoid
                    || s.snapshot.height != evidence.height
                {
                    return Err(Error::Format);
                }
            }
            case.history.push(Step {
                quote,
                admission,
                evidence,
            });
        }
        Ok(case)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root
            .join(format!("{:04}-{name}.json", self.history.len() + 1))
    }

    fn current(&self) -> Option<&SavedShare> {
        self.history.last()?.evidence.live_at_confirmation.as_ref()
    }

    fn closed(&self) -> bool {
        !self.history.is_empty() && self.current().is_none()
    }

    fn check_history(&self, node: &Mainnet) -> Result<()> {
        let tip = node.ready()?;
        for step in &self.history {
            let e = &step.evidence;
            if e.height > tip.height || node.header(e.height)?.hash != e.block_hash {
                return Err(Error::Action("A recorded block is no longer on this chain. Stop and check for a reorganization."));
            }
        }
        node.node.same_tip(&tip)
    }

    pub fn status(&self, node: &Mainnet) -> Result<Value> {
        self.check_history(node)?;
        let tip = node.ready()?;
        let record = self.current().map_or(&self.pilot.initial, |s| &s.record);
        let mut exact_input = false;
        let review = if let Some(s) = self.current() {
            let inspection = node.node.inspect(record, Some(&s.snapshot))?;
            exact_input = inspection.finding == Finding::ExactMatch;
            let review = if exact_input {
                Some(record.review(
                    &s.snapshot,
                    tip.height.checked_add(1).ok_or(Error::Overflow)?,
                )?)
            } else {
                None
            };
            json!({"finding":inspection.finding,"next_block":review,"snapshot":s.snapshot})
        } else {
            Value::Null
        };
        let pending = if let Some((q, sent)) = &self.pending {
            let id = sent.as_ref().map(|a| &a.txid).or(q.expected_txid.as_ref());
            let location = id.map(|txid| node.locate(txid, &tip)).transpose()?;
            let earliest = retirement_height(q)?;
            let next_step = match (&location, earliest) {
                (Some(Location::Indexed { .. }), _) => "confirm",
                (Some(Location::Mempool), _) => "wait_for_inclusion",
                (Some(Location::Unknown), Some(at)) if exact_input => {
                    if tip.height < q.next_height {
                        "wait_for_inclusion"
                    } else if tip.height < at {
                        "wait_for_finality"
                    } else {
                        "check_retire_expired"
                    }
                }
                _ => "check_history_and_receipt",
            };
            Some(
                json!({"operation":q.operation,"txid":id,"location":location,
                "next_step":next_step,
                "exact_call_height":earliest.map(|_|q.next_height.to_string()),
                "earliest_retirement_height":earliest.map(|height|height.to_string()),
                "blocks_until_retirement_check":earliest.map(|height|height.saturating_sub(tip.height).to_string()),
                "state":if sent.is_some() {"submitted_unconfirmed"} else {"unknown_do_not_resend"}}),
            )
        } else {
            None
        };
        node.node.same_tip(&tip)?;
        let state = if pending.is_some() {
            "pending"
        } else if self.closed() {
            "closed"
        } else if self.current().is_some() {
            "funded_history"
        } else {
            "prepared"
        };
        Ok(
            json!({"source":"local_journal_and_mainnet_state","state":state,"pending":pending,
            "terms":record.terms,"opening":record.address,"deposit_micronoid":self.pilot.deposit_micronoid.to_string(),
            "recorded_steps":self.history.len(),"height":tip.height.to_string(),"current":review,
            "last_txid":self.history.last().map(|s| &s.admission.txid),
            "last_confirmations":self.history.last().map(|s| tip.height.saturating_sub(s.evidence.height).saturating_add(1).to_string())}),
        )
    }

    /// Watch terms on a family node before the owner goes offline.
    pub fn watch(&self, node: &Mainnet) -> Result<Value> {
        if self.closed() || self.pending.is_some() {
            return Err(Error::Action(
                "Watch the latest confirmed opening or the initial prepared terms.",
            ));
        }
        self.audit(node)?;
        let record = self.current().map_or(&self.pilot.initial, |s| &s.record);
        let info: super::super::types::ObjectInfo = node
            .node
            .0
            .call("walletWatchObject", json!([record.opening_hex]))?;
        info.check(record)?;
        let stored: super::super::types::ObjectInfo = node
            .node
            .0
            .call("walletGetObjectOpening", json!([record.address]))?;
        stored.check(record)?;
        Ok(json!({"state":"watching","opening":record.address,"sent":false}))
    }

    /// Only continuing calls commit to an exact block through State0.
    /// Wait for the 18-block finality boundary before retiring a missed
    /// height. A missing transaction alone never justifies another payment.
    pub fn retire_expired(&self, node: &Mainnet) -> Result<Value> {
        let (q, _) = self
            .pending
            .as_ref()
            .ok_or(Error::Action("There is no pending operation."))?;
        let Some(earliest) = retirement_height(q)? else {
            return Err(Error::Action(
                "Funding and terminal payments have no exact-height successor. Check the receipt.",
            ));
        };
        let input = self.current().ok_or(Error::Format)?;
        let txid = q.expected_txid.as_deref().ok_or(Error::Format)?;
        self.check_history(node)?;
        let tip = node.ready()?;
        if tip.height < earliest
            || node.locate(txid, &tip)? != super::Location::Unknown
            || node
                .node
                .inspect(&input.record, Some(&input.snapshot))?
                .finding
                != Finding::ExactMatch
        {
            return Err(Error::Action(
                "Wait for finality. Check the original input, mempool and receipt.",
            ));
        }
        node.node.same_tip(&tip)?;
        let archive = self.root.join(format!("expired-{txid}"));
        fs::create_dir(&archive).map_err(|_| Error::File)?;
        // An interruption before moving the intent leaves the case blocked.
        let sent = self.path("sent");
        if sent.try_exists().map_err(|_| Error::File)? {
            fs::rename(sent, archive.join("sent.json")).map_err(|_| Error::File)?;
        }
        fs::rename(self.path("intent"), archive.join("intent.json")).map_err(|_| Error::File)?;
        Ok(json!({"state":"expired","txid":txid,"sent":false}))
    }

    pub fn review(&self, node: &Mainnet, family: &Mainnet, op: Operation) -> Result<Quote> {
        if self.pending.is_some() {
            return Err(PENDING);
        }
        if self.closed() || self.history.len() >= MAX_STEPS {
            return Err(Error::Action(
                "The case is closed or has reached its journal limit.",
            ));
        }
        self.check_history(node)?;
        let q = node.quote(&self.pilot, family, self.current(), op)?;
        q.validate_against(&self.pilot, self.current())?;
        Ok(q)
    }

    pub fn submit(mut self, node: &Mainnet, family: &Mainnet, op: Operation) -> Result<Value> {
        if !io::stdin().is_terminal() || !io::stderr().is_terminal() || !io::stdout().is_terminal()
        {
            return Err(Error::Action(
                "Use an interactive terminal to review a mainnet transaction.",
            ));
        }
        if !self.history.is_empty() {
            self.audit(node)?;
        }
        let q = self.review(node, family, op)?;
        let mut code = [0u8; 4];
        getrandom::fill(&mut code).map_err(|_| Error::Entropy)?;
        let phrase = format!("MAINNET {}", hex::encode(code));
        let details = serde_json::to_string_pretty(&q).map_err(|_| Error::Format)?;
        eprintln!("REAL NOID. One transaction. Check the addresses, amounts, fee and deadlines.\n{details}");
        eprintln!("{}", q.summary());
        eprintln!("Check the private Core backup for every role. An incorrect or lost key can lock the deposit.");
        eprintln!("Type {phrase} to authorize this transaction. Press Enter to cancel.");
        let mut answer = String::new();
        io::stdin()
            .read_line(&mut answer)
            .map_err(|_| Error::File)?;
        if answer.trim_end() != phrase {
            return Err(Error::Action("Cancelled. No wallet request sent."));
        }
        self.dispatch(node, family, &q)
    }

    fn dispatch(&mut self, node: &Mainnet, family: &Mainnet, reviewed: &Quote) -> Result<Value> {
        let fresh = self.review(node, family, reviewed.operation)?;
        if fresh != *reviewed {
            return Err(Error::Action("The quote changed. Review the new details."));
        }
        save(&self.path("intent"), &fresh)?;
        let admission = match node.send_once(&self.pilot, self.current(), &fresh) {
            Ok(sent) => sent,
            Err(Error::BeforeAuthorization) => {
                let mut suffix = [0u8; 16];
                getrandom::fill(&mut suffix).map_err(|_| Error::Uncertain)?;
                let archived = self
                    .root
                    .join(format!("rejected-{}.json", hex::encode(suffix)));
                fs::rename(self.path("intent"), archived).map_err(|_| Error::Uncertain)?;
                return Err(Error::BeforeAuthorization);
            }
            Err(_) => return Err(Error::Uncertain),
        };
        save(&self.path("sent"), &admission).map_err(|_| Error::Uncertain)?;
        Ok(
            json!({"state":"submitted_unconfirmed","txid":admission.txid,
            "operation":fresh.operation,"next":"Run confirm after inclusion. Do not submit again."}),
        )
    }

    pub fn confirm(
        &self,
        node: &Mainnet,
        txid: Option<String>,
        receipt: Option<String>,
    ) -> Result<Value> {
        let (q, sent) = self
            .pending
            .as_ref()
            .ok_or(Error::Action("No unresolved submission in this case."))?;
        self.check_history(node)?;
        let known = sent.as_ref().map(|s| &s.txid).or(q.expected_txid.as_ref());
        if known.is_some_and(|id| txid.as_ref().is_some_and(|provided| provided != id)) {
            return Err(Error::Invalid(
                "The transaction ID differs from the pending submission.",
            ));
        }
        let txid = known
            .cloned()
            .or(txid)
            .filter(|id| digest(id))
            .ok_or(Error::Invalid(
                "Use the funding transaction ID from Core history.",
            ))?;
        let admission = sent.clone().unwrap_or(Admission {
            txid,
            output_slot: None,
        });
        let data = match receipt {
            Some(text) => text,
            None => node.export(&admission, self.current())?,
        };
        let successor = q.validate_against(&self.pilot, self.current())?;
        let evidence = node.verify_step(q, &admission, self.current(), successor, data, None)?;
        if sent.is_none() {
            save(&self.path("sent"), &admission)?;
        }
        save(&self.path("proof"), &evidence)?;
        Ok(
            json!({"state":"confirmed","txid":evidence.txid,"height":evidence.height.to_string(),
            "block_hash":evidence.block_hash,"operation":q.operation,"payout":q.payout,
            "fee_micronoid":q.fee_micronoid.to_string(),
            "successor":evidence.live_at_confirmation.map(|s| s.snapshot)}),
        )
    }

    /// Recheck the complete chain of receipts, including older spent outputs.
    /// A second synchronized node needs no wallet keys to run this check.
    pub fn audit(&self, node: &Mainnet) -> Result<Value> {
        let mut previous = None;
        let mut events = vec![];
        let mut fees = 0u64;
        let mut returned = 0u64;
        let mut paid = 0u64;
        let mut funding = 0u64;
        for step in &self.history {
            let q = &step.quote;
            let e = &step.evidence;
            let successor = q.validate_against(&self.pilot, previous)?;
            node.verify_step(
                q,
                &step.admission,
                previous,
                successor,
                e.receipt_hex.clone(),
                Some(e),
            )?;
            events.push(
                json!({"operation":q.operation,"txid":e.txid,"height":e.height.to_string(),
                "block_hash":e.block_hash,"fee_micronoid":q.fee_micronoid.to_string(),
                "payout":q.payout,"retained_micronoid":q.retained_micronoid.to_string()}),
            );
            previous = e.live_at_confirmation.as_ref();
            funding += q.wallet_debit_micronoid;
            fees += q.fee_micronoid;
            if let Some(p) = q.payout {
                if p.address == q.terms.owner {
                    returned += p.amount_micronoid;
                } else if p.address == q.terms.recipient {
                    paid += p.amount_micronoid;
                } else {
                    return Err(Error::Format);
                }
            }
        }
        let retained = previous.map_or(0, |s| s.snapshot.amount_micronoid);
        if funding != paid + returned + fees + retained {
            return Err(Error::Format);
        }
        let status = self.status(node)?;
        Ok(
            json!({"source":"mainnet_receipt_verification","status":status,"verified_transactions":events,
            "wallet_debit_micronoid":funding.to_string(),"fees_micronoid":fees.to_string(),
            "paid_to_recipient_micronoid":paid.to_string(),"returned_to_owner_micronoid":returned.to_string(),
            "retained_after_last_receipt_micronoid":retained.to_string()}),
        )
    }

    /// Produce a shareable summary only for a completely closed pilot. A
    /// summary is an operator report. Verifiers still need the private proofs.
    pub fn report(&self, node: &Mainnet, include_ids: bool) -> Result<Value> {
        if !self.closed() || self.pending.is_some() {
            return Err(Error::Action(
                "A report requires a closed case and complete receipts.",
            ));
        }
        let audit = self.audit(node)?;
        let tip = node.ready()?;
        let last = self.history.last().ok_or(Error::Format)?;
        if tip.height.saturating_sub(last.evidence.height) < 17 {
            return Err(Error::Action(
                "Wait for 18 confirmations of the last payment.",
            ));
        }
        self.check_history(node)?;
        node.node.same_tip(&tip)?;
        let mut events = vec![];
        for step in &self.history {
            let q = &step.quote;
            let mut event = json!({"operation":q.operation,
                "fee_micronoid":q.fee_micronoid.to_string(),
                "payout_micronoid":q.payout.map_or(0,|p|p.amount_micronoid).to_string(),
                "retained_micronoid":q.retained_micronoid.to_string()});
            if include_ids {
                event["txid"] = json!(step.evidence.txid);
                event["height"] = json!(step.evidence.height.to_string());
                event["block_hash"] = json!(step.evidence.block_hash);
            }
            events.push(event);
        }
        Ok(
            json!({"source":"mainnet_operator_summary","genesis":self.pilot.genesis,
            "abi_version":tip.abi_version,"closed":true,"at_least_18_confirmations":true,
            "transaction_ids_included":include_ids,
            "warning":"This summary is not a proof. Recheck the original receipts on a separate node.",
            "events":events,"fees_micronoid":audit["fees_micronoid"],
            "wallet_debit_micronoid":audit["wallet_debit_micronoid"],
            "returned_to_owner_micronoid":audit["returned_to_owner_micronoid"],
            "paid_to_recipient_micronoid":audit["paid_to_recipient_micronoid"]}),
        )
    }

    pub fn export_family(&self, node: &Mainnet, output: &Path) -> Result<Value> {
        if self.pending.is_some() {
            return Err(PENDING);
        }
        let share = self.current().ok_or(Error::Action(
            "Confirm a live deposit before exporting a family QR.",
        ))?;
        self.audit(node)?;
        if node
            .node
            .inspect(&share.record, Some(&share.snapshot))?
            .finding
            != Finding::ExactMatch
        {
            return Err(Error::Action(
                "Check the latest contract and receipt before export.",
            ));
        }
        let bytes = family::encode(share)?;
        let check = family::read(
            &bytes,
            share.record.terms.recipient,
            Some(share.record.address),
            share
                .snapshot
                .height
                .checked_add(1)
                .ok_or(Error::Overflow)?,
        )?;
        if check.share != *share {
            return Err(Error::Format);
        }
        publish(output, &bytes)?;
        Ok(json!({"state":"exported","snapshot":share.snapshot,
            "warning":"Private family information. Send the commitment over a separate channel."}))
    }
}
