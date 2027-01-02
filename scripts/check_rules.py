"""Check the exported 16-step business rules with integer constraints.

This checks the ABI instruction logic for a specific public record. Core
checks the surrounding transaction, policy and authorization separately.
"""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

from z3 import And, Bool, If, Implies, Int, Not, Or, Solver, Xor, sat, unsat

MAX = 2**64 - 1


def require(condition, detail):
    if not condition:
        raise SystemExit(detail)


def address_words(address):
    # The Rust reader has already checked the Bech32m address. Unpack its
    # payload here to check the four destination constants independently.
    alphabet = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
    require(address.startswith("o1") and len(address) == 60, "Unexpected recipient encoding.")
    bits = "".join(f"{alphabet.index(c):05b}" for c in address[2:-6])
    require(bits[256:] == "0000", "Unexpected padding.")
    raw = int(bits[:256], 2).to_bytes(32, "big")
    return [int.from_bytes(raw[i:i+8], "little") for i in range(0, 32, 8)]


def check(record, exported):
    require(exported["kind"] == "custom_program", "Expected a custom program.")
    policy = exported["definition"]
    terms = record["terms"]
    schedule = terms["schedule"]
    h, idle, wait, cap = (int(schedule[k]) for k in (
        "handover_height", "idle_blocks", "review_blocks", "max_fee_micronoid"))
    window = schedule.get("request_window_blocks")
    if window is not None:
        require(2 <= window <= 2**32 - 1 and idle == 0, "Invalid fixed window.")
        last = h + window - 1
        due = last + wait
        require(due <= MAX, "Invalid collection block.")
    required = {
        "claim_authority": terms["owner"], "recovery_authority": terms["action_address"],
        "claim_recipient": terms["owner"], "recovery_recipient": terms["owner"],
        "deadline_height": h, "max_fee_micronoid": cap, "min_retained_micronoid": 2 * cap,
        "max_payout_micronoid": MAX, "claim_can_continue": window is None, "claim_can_close": True,
        "recovery_can_continue": True, "recovery_can_close": True, "unrestricted_payout_recipient": True,
    }
    require(all(policy[name] == value for name, value in required.items()), "Unexpected spending policy.")
    require(len(policy["program"]) == 16, "Unexpected instruction count.")
    recipient = address_words(terms["recipient"])
    height, prior, retained = Int("height"), Int("prior"), Int("retained")
    pending, closing, paying = Bool("pending"), Bool("closing"), Bool("paying")
    destination = [Int(f"word{i}") for i in range(4)]
    solver = Solver()
    solver.set(timeout=10000)
    for number in [height, prior, retained, *destination]:
        solver.add(number >= 0, number <= MAX)
    solver.add(Implies(closing, Not(paying)))

    def bit(condition):
        return If(condition, 1, 0)

    # Execute the serialized instructions, including conditional writes,
    # checked integer addition and the ABI's zero-initialized scratch state.
    values = {
        "state0": prior, "state1": bit(pending), "scratch0": 0, "scratch1": 0,
        "always": 1, "before_deadline": bit(height < h), "height": height, "zero": 0,
        "has_payout": bit(paying), "terminal": bit(closing), "retained": retained,
        **{f"payout_owner{i}": value for i, value in enumerate(destination)},
    }
    valid = []
    for instruction in policy["program"]:
        pred = instruction["predicate"]
        flag = values[pred["source"]]
        valid.append(Or(flag == 0, flag == 1))
        active = flag == (0 if pred["inverted"] else 1)
        values["immediate"] = int(instruction["immediate"])
        left, right = values[instruction["left"]], values[instruction["right"]]
        target = instruction["destination"]
        op = instruction["opcode"]
        if op == "add":
            update = left + right
            valid.append(Implies(active, update <= MAX))
        elif op == "equal":
            update = bit(left == right)
        elif op == "less_than":
            update = bit(left < right)
        elif op in ("assert_equal", "assert_less_or_equal"):
            valid.append(Implies(active, left == right if op == "assert_equal" else left <= right))
            continue
        else:
            raise SystemExit("Unknown opcode in the exported notice program.")
        values[target] = If(active, update, values[target])

    # Independently describe the intended decision table for every call
    # whose incoming pending counter is 0 or 1.
    before = height < h
    mature = And(pending, height >= prior)
    eligible = And(Not(pending), height >= prior)
    enough = retained >= 3 * cap + 1
    destination_matches = And(*[a == b for a, b in zip(destination, recipient)])
    request = And(Not(paying), eligible, enough)
    collect = And(paying, mature, retained == 2 * cap, destination_matches)
    expected = If(before, height + idle <= MAX, If(
        closing, Not(mature), And(height + wait <= MAX, Or(request, collect))))
    accepted = And(*valid)
    expected_threshold = If(before, height + idle, If(closing, prior, height + wait))
    expected_flag = If(Or(before, closing), bit(pending), bit(Not(pending)))
    owner = And(before, Not(pending), Not(closing))
    if window is not None:
        # Include the policy bit that denies owner continuation, independently
        # of the program. The last possible request still gets the full wait.
        accepted = And(accepted, Implies(before, closing))
        owner = And(before, Not(pending), closing)
        request = And(request, height <= last)
        expected = If(before, closing, If(closing, Not(mature), Or(request, collect)))
        expected_threshold = If(closing, prior, due)
        require(solver.check(accepted, Not(before), Not(closing), request, due - height < wait)
                == unsat, "A late request could shorten the review.")

    # A proof must have feasible examples. Empty success sets are errors.
    for label, case in {
        "owner": owner,
        "request": And(Not(before), Not(closing), request),
        "cancellation": And(Not(before), closing, pending, height < prior),
        "collection": And(Not(before), Not(closing), collect),
    }.items():
        require(solver.check(accepted, case) == sat, f"Missing feasible branch: {label}")
    for label, violation in {
        "acceptance": Xor(accepted, expected),
        "threshold": And(accepted, values["state0"] != expected_threshold),
        "pending flag": And(accepted, values["state1"] != expected_flag),
    }.items():
        require(solver.check(violation) == unsat, f"Failed or inconclusive rule check: {label}")
    kind = "fixed window" if window is not None else "rolling notice"
    print(f"PASS ({kind}). Four feasible branches, acceptance, next threshold and pending flag.")


def main():
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("reader", type=Path)
    arg.add_argument("--record", type=Path, help="One public JSON record. Omit for a new practice kit.")
    args = arg.parse_args()
    binary = args.reader.resolve()
    with tempfile.TemporaryDirectory(prefix="pusaka-rules-") as folder:
        if args.record:
            paths = [args.record]
        else:
            kit = Path(folder) / "kit"
            subprocess.run([binary, "issue", kit], check=True, stdout=subprocess.DEVNULL, timeout=60)
            paths = [kit / "family-1.json", kit / "family-2.json"]
        for path in paths:
            definition = subprocess.check_output([binary, "definition", path], timeout=30)
            check(json.loads(path.read_text(encoding="utf-8-sig")), json.loads(definition))


if __name__ == "__main__":
    main()
