//! The notice contract. This module is the only place that assembles ABI 3.
//! The node and offline rehearsal both consume the same canonical opening.
use crate::{wire::decimal, Error, PublicAddress, Result};
use noid_tx::experimental_object::{
    applications::allowance_wallet,
    integer_program::{
        unpack_state, Instruction as I, Opcode::*, Operand as O, Predicate as P,
        PredicateSource as S, Register as R,
    },
    policy, ObjectOpening, OPENING_BYTES,
};
use serde::{Deserialize, Serialize};

// Core 2.1.0, noid_chain/src/consensus/{params,fees}.rs. These are
// low-occupancy floors, not fixed quotes for an active network.
pub(crate) const CALL_FLOOR: u64 = 5_800;
pub(crate) const PAYMENT_FLOOR: u64 = 9_000;

/// The fixed handover selects the authority. Spending on one share can move
/// that share's earliest request forward, but never extends owner authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    #[serde(with = "decimal")]
    pub handover_height: u64,
    #[serde(with = "decimal")]
    pub idle_blocks: u64,
    /// A fixed window replaces inactivity updates. Existing schedules omit this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_window_blocks: Option<u32>,
    #[serde(with = "decimal")]
    pub review_blocks: u64,
    #[serde(with = "decimal")]
    pub max_fee_micronoid: u64,
}

impl Schedule {
    /// Last permitted request block and earliest collection block, both inclusive.
    pub fn fixed_window(&self) -> Result<Option<(u64, u64)>> {
        let Some(width) = self.request_window_blocks else {
            return Ok(None);
        };
        if width < 2 || self.idle_blocks != 0 {
            return Err(Error::Invalid(
                "A fixed window needs at least two blocks and no inactivity delay.",
            ));
        }
        let last = self
            .handover_height
            .checked_add(u64::from(width) - 1)
            .ok_or(Error::Overflow)?;
        let maturity = last
            .checked_add(self.review_blocks)
            .ok_or(Error::Overflow)?;
        Ok(Some((last, maturity)))
    }

    pub fn validate(&self) -> Result<()> {
        if self.handover_height == 0
            || self.review_blocks < 2
            || (self.fixed_window()?.is_none() && self.idle_blocks == 0)
        {
            return Err(Error::Invalid("Set a handover height and a request schedule. Allow at least two blocks for review."));
        }
        // A v2.1 one-input, two-output payment costs at least 9,000 microNOID
        // at low occupancy. The live fee may be higher.
        if self.max_fee_micronoid < PAYMENT_FLOOR {
            return Err(Error::Invalid("Allow at least 9000 microNOID per call."));
        }
        self.handover_height
            .checked_add(self.idle_blocks)
            .and_then(|h| h.checked_add(self.review_blocks))
            .and_then(|h| h.checked_add(self.review_blocks))
            .ok_or(Error::Overflow)?;
        self.minimum_deposit()?;
        Ok(())
    }

    /// The collection retains two capped fees. One more close returns the
    /// remaining reserve to the owner even if that close costs the cap.
    pub fn reserve(&self) -> Result<u64> {
        self.max_fee_micronoid.checked_mul(2).ok_or(Error::Overflow)
    }

    pub fn minimum_deposit(&self) -> Result<u64> {
        self.max_fee_micronoid
            .checked_mul(4)
            .and_then(|n| n.checked_add(1))
            .ok_or(Error::Overflow)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    pub owner: PublicAddress,
    pub recipient: PublicAddress,
    pub action_address: PublicAddress,
    pub schedule: Schedule,
}

impl Terms {
    pub fn opening(&self) -> Result<ObjectOpening> {
        let s = self.schedule;
        s.validate()?;
        let (owner, heir, action) = (self.owner.0, self.recipient.0, self.action_address.0);
        if owner == heir || heir == action || action == owner {
            return Err(Error::Invalid(
                "Use distinct owner, recipient and action addresses.",
            ));
        }
        let reserve = s.reserve()?;
        let mut opening = allowance_wallet(
            owner,
            action,
            None,
            s.handover_height,
            s.max_fee_micronoid,
            u64::MAX,
            reserve,
        );
        // Output 0 always returns to the owner on close. Output 1 may be
        // chosen by the owner before handover. Thereafter, bind every byte
        // of the destination and require an exact retained reserve.
        opening.recovery_recipient = owner;
        opening.rules.modes |= policy::CLAIM_CLOSE | policy::RECOVERY_CONTINUE;
        let before = P::BEFORE_DEADLINE;
        let after = before.not();
        let flag = P {
            source: S::Scratch0,
            inverted: false,
        };
        let requesting = P {
            source: S::Scratch1,
            inverted: false,
        };
        let word = |n: usize, operand| {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&heir.0[n * 8..n * 8 + 8]);
            I::new(
                AssertEqual,
                R::State0,
                operand,
                O::Immediate,
                u64::from_le_bytes(bytes),
            )
            .when(flag)
        };

        // State0 is the next threshold. State1 is 0 for idle, 1 for pending.
        // Scratch registers start at 0. The array length must match Core.
        let mut program = [
            I::new(Add, R::State0, O::Height, O::Immediate, s.idle_blocks).when(before),
            // A pending, mature request requires payout, even on an attempted close.
            I::new(LessThan, R::Scratch1, O::Height, O::State0, 0).when(after),
            I::new(LessThan, R::Scratch0, O::Scratch1, O::State1, 0).when(after),
            I::new(AssertEqual, R::State0, O::HasPayout, O::Scratch0, 0).when(after),
            I::new(AssertEqual, R::State0, O::Retained, O::Immediate, reserve).when(flag),
            word(0, O::PayoutOwner0),
            word(1, O::PayoutOwner1),
            word(2, O::PayoutOwner2),
            word(3, O::PayoutOwner3),
            // Scratch0 now means a continuing action after handover. A
            // request must leave room for a positive payout at the fee cap.
            I::new(Equal, R::Scratch0, O::Terminal, O::Zero, 0).when(after),
            I::new(LessThan, R::Scratch1, O::State1, O::Scratch0, 0),
            I::new(
                AssertLessOrEqual,
                R::State0,
                O::Immediate,
                O::Retained,
                reserve + s.max_fee_micronoid + 1,
            )
            .when(requesting),
            // A request cannot extend itself. The review starts at actual inclusion.
            I::new(AssertEqual, R::State0, O::State1, O::HasPayout, 0).when(flag),
            I::new(AssertLessOrEqual, R::State0, O::State0, O::Height, 0).when(flag),
            I::new(Equal, R::State1, O::State1, O::Zero, 0).when(flag),
            I::new(Add, R::State0, O::Height, O::Immediate, s.review_blocks).when(flag),
        ];
        if let Some((last, maturity)) = s.fixed_window()? {
            // Fixed windows allow withdrawal only before handover. Replace
            // the old check-in instruction with a cutoff check just after
            // Scratch1 has identified a request. Keep all payout checks.
            opening.rules.modes &= !policy::CLAIM_CONTINUE;
            program[..12].rotate_left(1);
            program[11] = I::new(AssertLessOrEqual, R::State0, O::Height, O::Immediate, last)
                .when(requesting);
            // No inclusion height in the successor. A transaction can survive
            // a delayed block, but cannot shorten the minimum review.
            program[15] = I::new(Add, R::State0, O::Zero, O::Immediate, maturity).when(flag);
        }
        opening.program = program.map(I::to_fields);
        opening.validate()?;
        Ok(opening)
    }

    pub fn initial(&self) -> Result<Record> {
        Record::from_opening(*self, &self.opening()?)
    }
}

/// A public file, one per allocation. It never carries a spending key, a
/// wallet backup or an assertion that a deposit actually exists.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub terms: Terms,
    pub address: PublicAddress,
    pub opening_hex: String,
}

impl Record {
    /// Export the exact, editable ABI 3 object definition that the official
    /// Core CLI accepts. Policy limits use JSON integers in this format.
    /// Keep it off the JavaScript number path.
    pub fn core_definition(&self) -> Result<serde_json::Value> {
        use serde_json::json;
        let opening = self.verify()?;
        let mut program = Vec::with_capacity(opening.program.len());
        for fields in opening.program {
            let op = I::from_fields(fields).ok_or(Error::Format)?;
            program.push(json!({
                "opcode":op.opcode, "destination":op.destination, "predicate":op.predicate,
                "left":op.left, "right":op.right, "immediate":op.immediate.to_string(),
            }));
        }
        let rules = opening.rules;
        Ok(json!({"kind":"custom_program","definition":{
            "program":program, "state":unpack_state(opening.state).map(|v|v.to_string()),
            "claim_authority":opening.claim_authority.to_bech32(),
            "recovery_authority":opening.recovery_authority.to_bech32(),
            "claim_recipient":opening.claim_recipient.to_bech32(),
            "recovery_recipient":opening.recovery_recipient.to_bech32(),
            "deadline_height":opening.deadline, "max_fee_micronoid":rules.max_fee,
            "max_payout_micronoid":rules.max_payout,"min_retained_micronoid":rules.min_retained,
            "claim_can_continue":rules.permits(true,false),"claim_can_close":rules.permits(true,true),
            "recovery_can_continue":rules.permits(false,false),"recovery_can_close":rules.permits(false,true),
            "unrestricted_payout_recipient":rules.modes & policy::ANY_PAYOUT_RECIPIENT != 0
        }}))
    }

    pub(crate) fn from_opening(terms: Terms, opening: &ObjectOpening) -> Result<Self> {
        Ok(Self {
            terms,
            address: PublicAddress(opening.root()),
            opening_hex: hex::encode(opening.to_bytes()?),
        })
    }

    /// Rebuild every immutable field. A valid checksum on a substituted
    /// opening does not bind a human-readable label to the actual program.
    pub fn verify(&self) -> Result<ObjectOpening> {
        let mut bytes = [0; OPENING_BYTES];
        hex::decode_to_slice(&self.opening_hex, &mut bytes).map_err(|_| Error::Format)?;
        let native = ObjectOpening::from_bytes(&bytes)?;
        let [threshold, pending] = unpack_state(native.state);
        let s = self.terms.schedule;
        let base = self.terms.opening()?;
        let valid_counters = if let Some((_, maturity)) = s.fixed_window()? {
            (threshold == 0 && pending == 0) || (threshold == maturity && pending <= 1)
        } else {
            let owner_update = threshold
                .checked_sub(s.idle_blocks)
                .is_some_and(|h| h < s.handover_height);
            let after_collection = threshold >= s.handover_height + 2 * s.review_blocks;
            match pending {
                0 => threshold == 0 || owner_update || after_collection,
                1 => threshold >= s.handover_height + s.review_blocks,
                _ => false,
            }
        };
        if self.opening_hex != hex::encode(bytes)
            || base.successor(native.state) != native
            || native.root() != self.address.0
            || !valid_counters
        {
            return Err(Error::Invalid(
                "The opening does not match the expected Pusaka terms.",
            ));
        }
        Ok(native)
    }

    pub fn check_recipient(&self, expected: PublicAddress) -> Result<()> {
        self.verify()?;
        if self.terms.recipient != expected {
            return Err(Error::Invalid(
                "This allocation names a different recipient.",
            ));
        }
        Ok(())
    }
}
