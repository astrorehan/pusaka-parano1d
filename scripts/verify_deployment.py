"""Check the public site and every download against the local release, without credentials."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, build_opener

from stage_site import check_report, digest


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def verify(origin, folder):
    target = urlsplit(origin)
    if (target.scheme != "https" or not target.hostname or target.username or target.password
            or target.query or target.fragment or target.path not in ("", "/")):
        raise ValueError("Supply a public HTTPS origin without credentials.")
    folder = folder.resolve()
    manifest = json.loads((folder / "downloads/manifest.json").read_text(encoding="utf-8"))
    if len(manifest) != 7:
        raise ValueError("Expected all seven archives.")
    check_report((folder / "evidence/settlements.json").read_text(encoding="ascii"))
    urls = {"": "text/html", "demo/": "text/html", "proof/": "text/html", "downloads/": "text/html",
            "robots.txt": "text/plain", "sitemap.xml": "xml", "social.png": "image/png",
            "engine/worker.js": "javascript", "engine/pusaka.js": "javascript",
            "engine/pusaka_bg.wasm": "application/wasm", "evidence/settlements.json": "application/json",
            "downloads/manifest.json": "application/json"}
    for item in manifest:
        rel = "downloads/" + item["file"]
        if not (folder / rel).resolve().is_relative_to(folder / "downloads"):
            raise ValueError("Invalid archive name.")
        if digest(folder / rel) != item["sha256"]:
            raise ValueError("Local package differs from the release manifest.")
        urls[rel] = urls[rel + ".sha256"] = ""

    def get(item):
        rel, mime = item
        source = folder / (rel + "index.html" if not rel or rel.endswith("/") else rel)
        with build_opener(NoRedirect()).open(origin.rstrip("/") + "/" + rel, timeout=60) as res:
            if res.status != 200 or mime not in res.headers.get("Content-Type", ""):
                raise ValueError(f"Unexpected response for /{rel}.")
            if mime == "text/html":
                policy = res.headers.get("Content-Security-Policy", "")
                if "frame-ancestors 'none'" not in policy or "connect-src 'self'" not in policy:
                    raise ValueError("Missing response policy.")
            if hashlib.file_digest(res, "sha256").hexdigest() != digest(source):
                raise ValueError(f"Public content differs at /{rel}.")
        return rel

    with ThreadPoolExecutor(max_workers=4) as pool:
        count = len(list(pool.map(get, urls.items())))
    print(f"{origin} matches {count} staged files, including all seven packages and checksums.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("origin")
    cli.add_argument("stage", type=Path)
    args = cli.parse_args()
    verify(args.origin, args.stage)
