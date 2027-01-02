"""Offline checks for the public report boundary. No files are published."""
import json
from pathlib import Path
import shutil
from subprocess import CompletedProcess
import tempfile
import unittest
from unittest.mock import patch
from urllib.error import HTTPError, URLError

from settlements import funding, prior_returns, read_case, summarize
from stage_site import ROOT, STATIC, check_report
from verify_deployment import fetch_digest, release_list, verify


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
    @patch("verify_deployment.build_opener")
    def test_get_retries_are_bounded_and_never_follow_redirects(self, opener):
        url = "https://site.example/demo/"
        get = opener.return_value.open
        get.side_effect = [URLError(ConnectionResetError()), TimeoutError(), ConnectionResetError()]
        with self.assertRaises(ConnectionResetError):
            fetch_digest(url, "text/html")
        self.assertEqual(get.call_count, 3)
        get.reset_mock()
        get.side_effect = HTTPError(url, 302, "Found", {}, None)
        with self.assertRaises(HTTPError):
            fetch_digest(url, "text/html")
        self.assertEqual(get.call_count, 1)

    def test_deployment_checks_local_inputs_before_any_download(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            (folder / "downloads").mkdir()
            dest = folder / "downloads/manifest.json"
            version = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]
            shutil.copyfile(ROOT / "docs/releases" / (version + ".json"), dest)
            manifest = release_list(folder)
            self.assertEqual(len(manifest), 7)
            for origin in ("http://localhost", "https://user@site.example", "https://site.example/?extra"):
                with self.assertRaises(ValueError):
                    verify(origin, folder)
            manifest[0]["file"] = "../private"
            dest.write_text(json.dumps(manifest, indent=2) + "\n", encoding="ascii", newline="\n")
            with self.assertRaises(ValueError):
                release_list(folder)

    @patch("settlements.subprocess.run")
    def test_retry_only_a_changed_tip_on_read_commands(self, run):
        args = (Path("pilot"), "19611", "report", Path("private"))
        changed = CompletedProcess([], 1, b"", b'{"code":"tip_changed"}')
        run.side_effect = [changed, CompletedProcess([], 0, b'{"closed":true}', b"")]
        self.assertEqual(read_case(*args), {"closed": True})
        self.assertEqual(run.call_count, 2)
        run.reset_mock()
        run.side_effect = [CompletedProcess([], 1, b"", b'{"code":"invalid_receipt"}')]
        with self.assertRaises(SystemExit):
            read_case(*args)
        self.assertEqual(run.call_count, 1)
        run.reset_mock()
        run.side_effect = [changed] * 3
        with self.assertRaises(SystemExit):
            read_case(*args)
        with self.assertRaises(ValueError):
            read_case(args[0], args[1], "review", args[3])
        self.assertEqual(run.call_count, 3)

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
        original = fixture(False)
        del original["events"][1]
        original["events"][-1].update(payout_micronoid="194200", fee_micronoid="5800")
        original.update(returned_to_owner_micronoid="194200", fees_micronoid="15800")
        returned = summarize(original, "cancel")
        safe["prior_returns"] = prior_returns([returned, returned])
        with self.assertRaises(ValueError):
            check_report(json.dumps(safe, indent=2) + "\n")
        for key in ("cancel", "payout"):
            item = safe[key]
            item.update(wallet_debit_micronoid="194200", fees_micronoid=str(int(item["fees_micronoid"]) - 4200))
            item["events"][0].update(retained_micronoid="188400", fee_micronoid="5800")
            item["events"][1]["retained_micronoid"] = "178400"
            net = "168400" if key == "cancel" else "108400"
            item["events"][2]["payout_micronoid"] = net
            item["returned_to_owner_micronoid" if key == "cancel" else "paid_to_recipient_micronoid"] = net
        check_report(json.dumps(safe, indent=2) + "\n")
        safe["prior_returns"]["txid"] = "private"
        with self.assertRaises(ValueError):
            check_report(json.dumps(safe, indent=2) + "\n")
        del safe["prior_returns"]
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
