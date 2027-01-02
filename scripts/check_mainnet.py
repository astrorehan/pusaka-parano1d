"""Check two dedicated mainnet wallets without asking either wallet to pay.

Only --watch stores public terms in the family Core profile. The report omits
wallet identities, contract terms, local paths and balances.
"""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--owner-port", type=int, default=19601)
    parser.add_argument("--family-port", type=int, default=19611)
    parser.add_argument("--watch", action="store_true", help="Store public terms in the family profile")
    parser.add_argument("--request-window-blocks", type=int, help="Check the fixed schedule for both test cases")
    args = parser.parse_args()
    if args.owner_port == args.family_port:
        raise SystemExit("Use two independent Core profiles.")

    def run(port, *command):
        result = subprocess.run(
            [args.binary.resolve(), "--port", str(port), *map(str, command)],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=90, check=False,
        )
        if result.returncode:
            raise SystemExit(f"Check {command[0]} failed. Check node readiness and the selected wallet.")
        return json.loads(result.stdout)

    owner = args.owner_port
    family = args.family_port
    a = run(owner, "health")
    b = run(family, "health")
    if not a["ready"] or not b["ready"] or a["health"]["tip_hash"] != b["health"]["tip_hash"]:
        raise SystemExit("Both nodes must report a fresh matching mainnet tip.")
    owner_wallet = run(owner, "wallet")
    family_wallet = run(family, "wallet")
    if ({item["address"] for item in owner_wallet["addresses"]} &
            {item["address"] for item in family_wallet["addresses"]}):
        raise SystemExit("Use separate owner and family wallets.")
    family_keys = {item["key_index"]: item["address"] for item in family_wallet["addresses"]}
    if not {1, 2, 3, 4} <= family_keys.keys():
        raise SystemExit("Generate the four inactive family addresses with Core.")
    budget = run(owner, "budget")
    if budget["sent"] or not budget["within_pilot_cap"]:
        raise SystemExit("Unexpected budget result.")
    with tempfile.TemporaryDirectory(prefix="pusaka-preflight-") as folder:
        openings = set()
        options = [] if args.request_window_blocks is None else [
            "--request-window-blocks", args.request_window_blocks]
        for case, recipient, action in [("cancel", 1, 2), ("collect", 3, 4)]:
            root = Path(folder) / case
            plan = run(owner, "prepare", root, "--family-port", family,
                       "--recipient-index", recipient, "--action-index", action, *options)
            terms = plan["terms"]
            if terms["schedule"].get("request_window_blocks") != args.request_window_blocks:
                raise SystemExit("Unexpected request schedule.")
            if (plan["sent"] or plan["state"] != "prepared" or
                    terms["owner"] != owner_wallet["active"]["address"] or
                    terms["recipient"] != family_keys[recipient] or
                    terms["action_address"] != family_keys[action]):
                raise SystemExit("Unexpected roles in the local plan.")
            openings.add(plan["opening"])
            if args.watch:
                result = run(family, "watch", root)
                if result["sent"] or result["state"] != "watching" or result["opening"] != plan["opening"]:
                    raise SystemExit("Core did not retain the expected opening.")
            for port in [owner, family]:
                status = run(port, "status", root)
                if status["recorded_steps"] or status["state"] != "prepared" or status["opening"] != plan["opening"]:
                    raise SystemExit("Unexpected journal state.")
            if list(root.glob("*-intent.json")):
                raise SystemExit("Unexpected transaction intent.")
        if len(openings) != 2:
            raise SystemExit("Expected distinct contract openings.")
    print(json.dumps({
        "checked_utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "source": "two_local_core_profiles", "genesis": a["genesis"],
        "shared_height_at_start": a["health"]["height"], "shared_block_hash": a["health"]["tip_hash"],
        "abi_version": a["health"]["abi_version"], "distinct_wallets": True,
        "openings_checked": len(openings), "family_read_back": args.watch,
        "schedule": "fixed_window" if args.request_window_blocks is not None else "rolling_notice",
        "budget": budget, "submitted_by_check": 0, "funded_lifecycle_verified": False,
    }, indent=2))


if __name__ == "__main__":
    main()
