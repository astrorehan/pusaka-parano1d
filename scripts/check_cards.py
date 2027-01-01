"""Check a fresh practice export with independent readers. No wallet input."""
import argparse
from base64 import urlsafe_b64decode
from itertools import combinations
import json
from pathlib import Path
import subprocess
import tempfile

from cryptography.hazmat.primitives.ciphers.aead import AESGCM
from PIL import Image, ImageFilter
import pypdfium2
from shamir_mnemonic import combine_mnemonics
import zxingcpp


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def decode(image):
    code = zxingcpp.read_barcode(image)
    require(code is not None, "A test card could not be decoded.")
    return code.text


def check(binary, stress):
    with tempfile.TemporaryDirectory(prefix="pusaka-cards-") as work:
        def run(*args):
            process = subprocess.run([binary, *args], cwd=work, capture_output=True,
                                     check=False, timeout=60)
            if process.returncode:
                try:
                    code = json.loads(process.stderr)["code"]
                except (ValueError, KeyError):
                    code = "process_error"
                raise SystemExit(f"Independent reader failed during {args[0]} ({code}).")
            return json.loads(process.stdout)

        run("issue", "kit")
        kit = Path(work) / "kit"
        with pypdfium2.PdfDocument(kit / "cards.pdf") as document:
            require(len(document) == 1, "Expected a single A4 sheet.")
            page = document[0]
            bitmap = page.render(scale=2.5)
            paper = bitmap.to_pil().convert("RGB")
        cards, originals = [], []
        for i, name in enumerate(["owner", "contact-1", "contact-2", "contact-3"]):
            left, top = 32 + (i % 2) * 273, 89 + (i // 2) * 338
            box = (left, top, left + 258, top + 323)
            card = paper.crop(tuple(round(n * 2.5) for n in box))
            originals.append(card)
            card = card.rotate(5, expand=True, fillcolor="white").filter(ImageFilter.GaussianBlur(0.72))
            photo = Path(work) / f"{name}.jpg"
            card.save(photo, quality=85)
            with Image.open(photo) as jpeg, Image.open(kit / f"{name}.png") as png:
                data = decode(jpeg)
                require(data == decode(png), "The printed card differs from its original QR.")
                cards.append(data.split("."))

        for a, b in combinations([1, 2, 3], 2):
            key = combine_mnemonics([cards[i][-1] for i in (0, a, b)])
            _, kit_id, envelope, _ = cards[0]
            wallet = urlsafe_b64decode(envelope)
            seed = AESGCM(key).decrypt(wallet[:12], wallet[12:], b"pusaka/practice/v1/wallet/" + kit_id.encode())
            require(len(seed) == 32, "Invalid wallet length.")
            record = (kit / "current.pusaka").read_text(encoding="ascii").split(".")
            require(record[:2] == ["PUSAKA-RECORD1", kit_id], "Unexpected record header.")
            payload = urlsafe_b64decode(record[2] + "===")
            clear = AESGCM(key).decrypt(payload[:12], payload[12:], b"pusaka/practice/v1/record/" + kit_id.encode())
            require(json.loads(clear)["snapshot"] == json.loads((kit / "snapshot.json").read_bytes()),
                    "The independent reader found a different snapshot.")
        result = run("recover", "--card", "owner.jpg", "--card", "contact-1.jpg",
                     "--card", "contact-3.jpg", "--expect", "kit/addresses.json",
                     "--copy", "kit/current.pusaka", "--snapshot", "kit/snapshot.json")
        require(result["identity_check"] == "addresses_match" and result["matching_share"],
                "Could not recover from three simulated photographs.")
        if not stress:
            return
        # Include the printed labels in the capture. The family codes use a
        # higher QR version, so they have their own size and rotation cases.
        for angle, width, blur, quality in [
            (5, 645, 0.72, 85), (0, 430, 0.2, 90), (-12, 540, 0.55, 82),
            (7, 385, 0.45, 84), (3, 1080, 0.9, 90),
        ]:
            args = ["recover", "--expect", "kit/addresses.json"]
            for index, card in enumerate(originals):
                image = card.resize((width, round(width * 323 / 258)))
                image = image.rotate(angle, expand=True, fillcolor="white")
                dest = Path(work) / f"scan-{index}.jpg"
                image.filter(ImageFilter.GaussianBlur(blur)).save(dest, quality=quality)
                args.extend(["--card", dest])
            require(run(*args)["identity_check"] == "addresses_match", "Wrong recovered addresses.")
        for i in (1, 2):
            terms = json.loads((kit / f"family-{i}.json").read_bytes())
            with Image.open(kit / f"family-{i}.png") as image:
                original = image.convert("RGB")
            for angle, width, blur in [(0, 720, 0), (17, 630, 0.6), (7, 405, 0.45), (-6, 1000, 0.6)]:
                image = original.resize((width, width))
                image = image.rotate(angle, expand=True, fillcolor="white", resample=Image.Resampling.BICUBIC)
                dest = Path(work) / "family.jpg"
                image.filter(ImageFilter.GaussianBlur(blur)).save(dest, quality=84)
                loaded = run("family", dest, "--height", "240000", "--recipient",
                             terms["terms"]["recipient"], "--commitment", terms["address"])
                require(loaded["share"]["record"] == terms, "The rebuilt public opening changed.")


def main():
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("reader", type=Path, help="Path to the pusaka CLI binary")
    arg.add_argument("--stress", type=int, metavar="KITS", help="Run 28 extra image checks per fresh kit")
    args = arg.parse_args()
    rounds = 1 if args.stress is None else args.stress
    require(rounds > 0, "Choose at least one kit.")
    for n in range(rounds):
        check(args.reader.resolve(), args.stress is not None)
        print(f"Kit {n+1} of {rounds} passed independent recovery and image checks.", flush=True)


if __name__ == "__main__":
    main()
