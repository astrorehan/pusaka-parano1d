"""Offline checks for the public report boundary. No files are published."""
import json
import unittest

from settlements import funding, summarize
from stage_site import STATIC, check_report


def fixture(payout):
    # Deliberately include private and unexpected fields at both levels.
    rows = [("fund", 0, 200000), ("request", 0, 190000)]
    if payout:
        rows.extend([("collect", 120000, 60000), ("return_reserve", 50000, 0)])
    else:
        rows.append(("cancel", 180000, 0))
    return {
        "abi_version": 3, "closed": True, "source": "mainnet_operator_summary",
        "transaction_ids_included": False, "at_least_18_confirmations": True,
        "wallet_debit_micronoid": "210000", "fees_micronoid": str(10000 * len(rows)),
        "paid_to_recipient_micronoid": "120000" if payout else "0",
        "returned_to_owner_micronoid": "50000" if payout else "180000",
        "address": "private", "extra": {"txid": "private"},
        "events": [{"operation": op, "fee_micronoid": "10000",
                    "payout_micronoid": str(paid), "retained_micronoid": str(retained),
                    "height": "private", "receipt_hex": "private"} for op, paid, retained in rows],
    }


class PublicRelease(unittest.TestCase):
    def test_funding_is_not_a_settlement(self):
        raw = {
            "source": "mainnet_receipt_verification", "wallet_debit_micronoid": "210000",
            "status": {"height": "37", "opening": "private", "pending": {"txid": "private"}},
            "verified_transactions": [{"operation": "fund", "height": "20", "fee_micronoid": "10000",
                                       "retained_micronoid": "200000", "txid": "private", "payout": None,
                                       "block_hash": "private"}],
        }
        _, selected = funding(raw)
        public = {"funding": [selected, selected.copy()]}
        text = json.dumps(public, indent=2) + "\n"
        check_report(text)
        self.assertNotIn('private', text)
        self.assertNotIn('payout', text)
        public["funding"][0]["extra"] = "private"
        with self.assertRaises(ValueError):
            check_report(json.dumps(public, indent=2) + "\n")
        raw["status"]["height"] = "36"
        with self.assertRaises(ValueError):
            funding(raw)

    def test_summary_allowlist(self):
        safe = {name: summarize(fixture(name == "payout"), name) for name in ("cancel", "payout")}
        report = json.dumps(safe, indent=2) + "\n"
        self.assertNotIn("private", report)
        check_report(report)
        safe["cancel"]["events"][0]["address"] = "private"
        with self.assertRaises(ValueError):
            check_report(json.dumps(safe, indent=2) + "\n")

    def test_reject_unsafe_or_incomplete_reports(self):
        for key, value in (("source", "simulation"), ("abi_version", 2), ("closed", False),
                           ("transaction_ids_included", True), ("at_least_18_confirmations", False),
                           ("fees_micronoid", "41000"), ("wallet_debit_micronoid", "1.00"),
                           ("paid_to_recipient_micronoid", "00120000")):
            with self.subTest(key=key), self.assertRaises(ValueError):
                summarize({**fixture(True), key: value}, "payout")
        for key, value in (("operation", "cancel"), ("payout_micronoid", "130000"),
                           ("fee_micronoid", "0"), ("retained_micronoid", "59000")):
            case = fixture(True)
            case["events"][2][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                summarize(case, "payout")

    def test_no_private_build_artifacts(self):
        for path in ("data/wallet.key", ".env", "assets/secret.js.map", "engine/pilot.json",
                     "proof/0001-proof.json", "evidence/family-funded.png", "downloads/test.zip"):
            self.assertIsNone(STATIC.fullmatch(path))


if __name__ == "__main__":
    unittest.main()
