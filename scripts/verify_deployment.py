"""Check the public site and every download against the local release, without credentials."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
from http.client import IncompleteRead
import json
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, build_opener

from stage_site import ROOT, STATIC, TARGETS, TOOLS, check_report, digest


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def fetch_digest(url, mime):
    """Retry interrupted GETs. A wrong digest or a redirect is a hard failure."""
    for attempt in range(3):
        try:
            with build_opener(NoRedirect()).open(url, timeout=60) as res:
                if res.status != 200 or mime not in res.headers.get("Content-Type", ""):
                    raise ValueError(f"Unexpected response for {url}.")
                if mime == "text/html":
                    policy = res.headers.get("Content-Security-Policy", "")
                    if "frame-ancestors 'none'" not in policy or "connect-src 'self'" not in policy:
                        raise ValueError("Missing response policy.")
                return hashlib.file_digest(res, "sha256").hexdigest()
        except HTTPError as error:
            if error.code not in (502, 503, 504) or attempt == 2:
                raise
        except URLError as error:
            if not isinstance(error.reason, (ConnectionError, TimeoutError)) or attempt == 2:
                raise
        except (ConnectionError, TimeoutError, IncompleteRead):
            if attempt == 2:
                raise


def release_list(folder):
    version = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]
    manifest_path = folder / "downloads/manifest.json"
    published = ROOT / "docs/releases" / (version + ".json")
    if digest(published) != digest(manifest_path):
        raise ValueError("The staged checksums differ from the release list in the repository.")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    expected = {f"pusaka-{tool}-{version}-{target}.{suffix}"
                for platform, (target, suffix) in TARGETS.items()
                for tool in TOOLS if platform == "Windows" or tool != "desktop"}
    if len(manifest) != len(expected) or {item["file"] for item in manifest} != expected:
        raise ValueError("Expected the seven archives for this version.")
    return manifest


def verify(origin, folder):
    target = urlsplit(origin)
    if (target.scheme != "https" or not target.hostname or target.username or target.password
            or target.query or target.fragment or target.path not in ("", "/")):
        raise ValueError("Supply a public HTTPS origin without credentials.")
    folder = folder.resolve()
    manifest = release_list(folder)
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
        if (digest(folder / rel) != item["sha256"] or (folder / rel).stat().st_size != item["bytes"]
                or (folder / (rel + ".sha256")).read_text(encoding="ascii").strip()
                != f'{item["sha256"]}  {item["file"]}'):
            raise ValueError("Local package differs from the release manifest.")
        urls[rel] = urls[rel + ".sha256"] = ""

    # Include all static assets, including lazily loaded pages, fonts and
    # third-party notices. Only paths from the release allowlist may go out.
    content_types = {".css": "text/css", ".js": "javascript", ".webp": "image/webp",
                     ".woff2": "font/woff2", ".svg": "image/svg+xml", ".png": "image/png"}
    for file in folder.rglob("*"):
        name = file.relative_to(folder).as_posix()
        if file.is_file() and STATIC.fullmatch(name):
            if file.is_symlink() or not file.resolve().is_relative_to(folder):
                raise ValueError("Unexpected link in the static release.")
            if file.name == "index.html":
                urls[name[:-len("index.html")]] = "text/html"
            else:
                urls.setdefault(name, content_types.get(file.suffix, ""))

    def get(item):
        rel, mime = item
        source = folder / (rel + "index.html" if not rel or rel.endswith("/") else rel)
        if fetch_digest(origin.rstrip("/") + "/" + rel, mime) != digest(source):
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
