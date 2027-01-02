"""Publish only aggregate settlement data after two local Core profiles agree.

Uses read-only audit and report commands. It cannot authorize or retry an operation.
"""
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
FIELDS = ("fees_micronoid", "wallet_debit_micronoid", "returned_to_owner_micronoid",
          "paid_to_recipient_micronoid")
DEPOSITS = (188400, 200000)
AMOUNTS = ("fee_micronoid", "payout_micronoid", "retained_micronoid")
SEQUENCES = {
    "cancel": (["fund", "check_in", "request", "cancel"], ["fund", "request", "cancel"],
               ["fund", "cancel"]),
    "payout": (["fund", "request", "collect", "return_reserve"],),
}


def amount(text):
    if (not isinstance(text, str) or not text.isascii() or not text.isdecimal()
            or len(text) > 7 or str(int(text)) != text):
        raise ValueError("Expected a bounded microNOID amount.")
    return int(text)


def summarize(raw, name):
    if (raw.get("source") != "mainnet_operator_summary" or raw.get("abi_version") != 3
            or raw.get("closed") is not True or raw.get("transaction_ids_included") is not False
            or raw.get("at_least_18_confirmations") is not True):
        raise ValueError("Expected a finalized, redacted Core pilot report.")
    return amounts_and_events(raw, name)


def funding(raw):
    """Keep the original funding result independent of the current deposit state."""
    if raw.get("source") != "mainnet_receipt_verification":
        raise ValueError("Expected a complete receipt audit.")
    first = raw["verified_transactions"][0]
    if (first["operation"] != "fund" or first["payout"] is not None
            or int(raw["status"]["height"]) - int(first["height"]) < 17):
        raise ValueError("Wait for a confirmed deposit with 18 confirmations.")
    identity = tuple(first[key] for key in ("txid", "block_hash", "height"))
    if not all(isinstance(value, str) and value for value in identity):
        raise ValueError("Missing receipt identity.")
    clean = {
        "deposited_micronoid": str(amount(first["retained_micronoid"])),
        "funding_fee_micronoid": str(amount(first["fee_micronoid"])),
        "wallet_debit_micronoid": str(amount(raw["wallet_debit_micronoid"])),
    }
    check_funding(clean)
    return identity, clean


def check_funding(item):
    if set(item) != {"deposited_micronoid", "funding_fee_micronoid", "wallet_debit_micronoid"}:
        raise ValueError("Unexpected funding fields.")
    initial, fee, debit = [amount(item[k]) for k in (
        "deposited_micronoid", "funding_fee_micronoid", "wallet_debit_micronoid")]
    if initial not in DEPOSITS or not 5800 <= fee <= 30000 or initial + fee != debit:
        raise ValueError("Deposit amounts do not reconcile.")


def amounts_and_events(raw, name):
    """Select the public fields and check conservation using integer amounts."""
    if [e["operation"] for e in raw["events"]] not in SEQUENCES[name]:
        raise ValueError("Unexpected sequence.")
    summary = {key: str(amount(raw[key])) for key in FIELDS}
    fees, debit, returned, paid = map(int, summary.values())
    remaining = debit
    totals = [0, 0, 0]
    events = []
    for e in raw["events"]:
        op = e["operation"]
        fee, payout, retained = [amount(e[key]) for key in AMOUNTS]
        minimum_fee = 9000 if op == "collect" else 5800
        if not minimum_fee <= fee <= 30000 or fee + payout + retained != remaining:
            raise ValueError("Invalid fee or unbalanced operation.")
        if op == "fund" and retained not in DEPOSITS:
            raise ValueError("Unexpected starting deposit.")
        if op == "collect" and retained != 60000:
            raise ValueError("The pilot reserve must equal twice the fee cap.")
        if (payout > 0) != (op in ("cancel", "collect", "return_reserve")):
            raise ValueError("Unexpected payout.")
        remaining = retained
        totals[0] += fee
        totals[1 if op != "collect" else 2] += payout
        events.append({"operation": op, **{key: str(amount(e[key])) for key in AMOUNTS}})
    if totals != [fees, returned, paid] or remaining != 0:
        raise ValueError("Settlement totals do not reconcile.")
    # Do not copy source objects, arbitrary keys, wallet identifiers or block data.
    return {**summary, "events": events}


def prior_returns(reports):
    """Reduce the two early closes to totals, without linking either wallet."""
    if len(reports) != 2 or any(
            [step["operation"] for step in report["events"]] != ["fund", "cancel"]
            or report["events"][0]["retained_micronoid"] != "200000"
            for report in reports):
        raise ValueError("Expected two original pre-request returns.")
    return {key: str(sum(amount(item[key]) for item in reports)) for key in FIELDS}


def reconcile_returns(report):
    earlier = report["prior_returns"]
    if set(earlier) != set(FIELDS):
        raise ValueError("Unexpected return fields.")
    fees, debit, returned, paid = (amount(earlier[k]) for k in FIELDS)
    funded = sum(amount(report[k]["wallet_debit_micronoid"]) for k in SEQUENCES)
    if (paid or fees + returned != debit or not 411600 <= debit <= 460000
            or not 340000 <= returned <= 388400 or funded != returned):
        raise ValueError("The prior returns must cover the exact new debit.")


def read_case(binary, port, command, folder):
    """Retry a read if Core accepted a block while checking the journal."""
    if command not in ("audit", "report"):
        raise ValueError("Only read-only receipt checks are supported.")
    for _ in range(3):
        out = subprocess.run([binary.resolve(), "--port", port, command, folder],
                             capture_output=True, timeout=240)
        if out.returncode == 0:
            return json.loads(out.stdout)
        try:
            error = json.loads(out.stderr)
        except (ValueError, UnicodeError):
            error = None
        if not isinstance(error, dict) or error.get("code") != "tip_changed":
            raise SystemExit(f"Core {command} failed on port {port}. Check the private journal locally.")
    raise SystemExit("The tip changed during three consecutive checks. Try again after synchronization.")


def verify_case(binary, folder, name, funding_only, identities):
    checks = []
    for port in ("19601", "19611"):
        audit = read_case(binary, port, "audit", folder)
        identity, deposit = funding(audit)
        checked = deposit if funding_only else summarize(read_case(binary, port, "report", folder), name)
        if not funding_only and checked["events"][0]["retained_micronoid"] != deposit["deposited_micronoid"]:
            raise ValueError("The audit and settlement refer to different deposits.")
        # Compare the full private receipt chain as well as the public amounts.
        # The two local tips can differ while both still agree on each receipt.
        records = audit["verified_transactions"]
        if not funding_only and len(records) != len(checked["events"]):
            raise ValueError("The journal changed during verification.")
        checks.append((identity, checked, records))
    if checks[0] != checks[1]:
        raise SystemExit("The two profiles disagree.")
    identity, result, _ = checks[0]
    if identity[0] in identities:
        raise SystemExit("Duplicate funding transaction.")
    identities.add(identity[0])
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("cancel", type=Path)
    parser.add_argument("payout", type=Path)
    parser.add_argument("--funding-only", action="store_true",
                        help="Verify only the two original funding receipts. Make no claim about closure.")
    parser.add_argument("--prior-returns", type=Path, nargs=2, metavar=("FIRST", "SECOND"),
                        help="Verify two earlier returns separately and include only their totals.")
    parser.add_argument("--output", type=Path, default=ROOT / "public/evidence/settlements.json")
    args = parser.parse_args()
    results, identities = {}, set()
    if args.cancel.resolve() == args.payout.resolve():
        raise SystemExit("The two cases must be different.")
    for name in SEQUENCES:
        results[name] = verify_case(args.binary, getattr(args, name), name, args.funding_only, identities)
    if args.funding_only:
        results = {"funding": list(results.values())}
        if args.output.exists() and "funding" not in json.loads(args.output.read_text(encoding="ascii")):
            raise SystemExit("Refusing to replace a settlement report with funding evidence.")
    if args.prior_returns:
        if args.funding_only:
            raise SystemExit("Use prior returns only with complete settlement reports.")
        results["prior_returns"] = prior_returns([
            verify_case(args.binary, path, "cancel", False, identities) for path in args.prior_returns])
        reconcile_returns(results)
    args.output.parent.mkdir(exist_ok=True, parents=True)
    args.output.write_text(json.dumps(results, indent=2) + "\n", encoding="ascii", newline="\n")
    print("Saved two matching summaries without addresses, transaction IDs, heights or proof files.")


if __name__ == "__main__":
    main()
