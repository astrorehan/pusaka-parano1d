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
    if initial != 200000 or not 5800 <= fee <= 30000 or initial + fee != debit:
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
        if not 5800 <= fee <= 30000 or fee + payout + retained != remaining:
            raise ValueError("Invalid fee or unbalanced operation.")
        if op == "fund" and retained != 200000:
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("cancel", type=Path)
    parser.add_argument("payout", type=Path)
    parser.add_argument("--funding-only", action="store_true",
                        help="Verify only the two original funding receipts. Make no claim about closure.")
    parser.add_argument("--output", type=Path, default=ROOT / "public/evidence/settlements.json")
    args = parser.parse_args()
    results, identities = {}, set()
    if args.cancel.resolve() == args.payout.resolve():
        raise SystemExit("The two cases must be different.")
    for name in SEQUENCES:
        checks = []
        for port in ("19601", "19611"):
            def run(command):
                out = subprocess.run([args.binary.resolve(), "--port", port, command, getattr(args, name)],
                                     stdout=subprocess.PIPE, check=True, timeout=240)
                return json.loads(out.stdout)
            identity, deposit = funding(run("audit"))
            checks.append((identity, deposit if args.funding_only else summarize(run("report"), name)))
        if checks[0] != checks[1]:
            raise SystemExit("The two profiles disagree.")
        identity, results[name] = checks[0]
        if identity[0] in identities:
            raise SystemExit("Both cases reference the same funding transaction.")
        identities.add(identity[0])
    if args.funding_only:
        results = {"funding": list(results.values())}
        if args.output.exists() and "funding" not in json.loads(args.output.read_text(encoding="ascii")):
            raise SystemExit("Refusing to replace a settlement report with funding evidence.")
    args.output.parent.mkdir(exist_ok=True, parents=True)
    args.output.write_text(json.dumps(results, indent=2) + "\n", encoding="ascii", newline="\n")
    print("Saved two matching summaries without addresses, transaction IDs, heights or proof files.")


if __name__ == "__main__":
    main()
