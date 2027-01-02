"""Copy a reviewed static build and seven verified packages to a new directory.

This script never reads the Core profiles. It does not call Vercel.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import tarfile
import zipfile

from settlements import ROOT, SEQUENCES, amounts_and_events, check_funding, reconcile_returns

DIST = ROOT / "dist"
TARGETS = {
    "Windows": ("x86_64-pc-windows-gnu", "zip"),
    "Linux": ("x86_64-unknown-linux-musl", "tar.gz"),
}
STATIC = re.compile(
    r"(?:(?:proof/|downloads/|demo/)?index\.html|favicon\.svg|flower\.svg|theme\.js|splash\.css|"
    r"social\.png|sitemap\.xml|robots\.txt|"
    r"terraces-(?:tall|wide)\.webp|(?:hero|landing)/(?:landscape-v2/)?[\w.-]+\.webp|"
    r"assets/[\w.-]+\.(?:js|woff2|css|svg|webp)|engine/(?:pusaka_bg\.wasm|worker\.js|pusaka\.js)|"
    r"licenses/(?:web\.md|(?:Pusaka|Geist|Geist-Mono|Fraunces|engine)\.txt)|"
    r"evidence/settlements\.json)"
)
TOOLS = {"desktop": "pusaka-parano1d", "reader": "pusaka", "mainnet": "pusaka-mainnet", "vault": "pusaka-vault"}


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def packages(directory):
    version = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]
    expected = (DIST / "evidence/settlements.json").read_bytes()
    for platform, (target, suffix) in TARGETS.items():
        for tool, exe in TOOLS.items():
            windows = platform == "Windows"
            if not windows and tool == "desktop":
                continue
            prefix = f"pusaka-{tool}-{version}-{target}"
            file = directory / f"{prefix}.{suffix}"
            checksum = file.with_name(file.name + ".sha256")
            sha256 = digest(file)
            if checksum.read_text(encoding="ascii").strip() != f"{sha256}  {file.name}":
                raise ValueError(f"Checksum mismatch for {file.name}")
            report = f"{prefix}/public/evidence/settlements.json"
            if windows:
                with zipfile.ZipFile(file) as archive:
                    if archive.testzip() is not None:
                        raise ValueError(f"Bad ZIP {file.name}")
                    entries = archive.namelist()
                    summary = archive.read(report)
            else:
                with tarfile.open(file, "r:gz") as archive:
                    if not all(item.isfile() for item in archive):
                        raise ValueError("Links and directories are not allowed.")
                    entries = archive.getnames()
                    summary = archive.extractfile(report).read()
            if summary != expected:
                raise ValueError(f"The report in {file.name} differs from the website.")
            files = {"README.md", "START.txt", exe + (".exe" if windows else ""),
                     "third-party/parano1d/NOTICE", "third-party/parano1d/LICENSE",
                     f"third-party/{tool}-licenses.txt", "docs/mainnet-preflight.json",
                     "public/evidence/settlements.json"}
            files.update(f"docs/{name}.md" for name in (
                "CONTRACT", "INTEGRATION", "MAINNET", "PRIOR-WORK", "READER", "SECURITY",
                "VAULT", "VERIFICATION"))
            if tool == "desktop":
                files.update({"WebView2Loader.dll", "third-party/desktop/webview2-LICENSE.txt",
                              "third-party/desktop/webview2-NOTICE.txt"})
                files.update("third-party/web/" + name for name in
                             ("Pusaka.txt", "web.md", "Geist.txt", "Geist-Mono.txt", "Fraunces.txt"))
            if windows and tool == "mainnet":
                files.add("scripts/pilot-core.ps1")
            if sorted(entries) != sorted(f"{prefix}/{path}" for path in files):
                raise ValueError(f"Review archive content for {file.name}.")
            yield file, checksum, {"platform": platform, "tool": tool, "file": file.name,
                                   "bytes": file.stat().st_size, "sha256": sha256}


def check_report(text):
    report = json.loads(text)
    if set(report) == {"funding"}:
        if not isinstance(report["funding"], list) or len(report["funding"]) != 2:
            raise ValueError("Expected two deposits.")
        for item in report["funding"]:
            check_funding(item)
    elif set(report) - {"prior_returns"} != set(SEQUENCES):
        raise ValueError("Unexpected cases.")
    else:
        for name in SEQUENCES:
            item = report[name]
            clean = amounts_and_events(item, name)
            if clean != item:
                raise ValueError("Do not publish extra fields.")
        if "prior_returns" in report:
            reconcile_returns(report)
    if text != json.dumps(report, indent=2) + "\n":
        raise ValueError("Use the summary generator output verbatim.")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("packages", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    out = args.output.resolve()
    if out.is_relative_to(ROOT) or out.exists():
        raise SystemExit("Use a new directory outside the repository.")
    files = []
    for path in sorted(DIST.rglob("*")):
        if path.is_symlink() or not path.resolve().is_relative_to(DIST):
            raise SystemExit("Only regular build files can be published.")
        if path.is_dir():
            continue
        rel = path.relative_to(DIST).as_posix()
        if not STATIC.fullmatch(rel):
            raise SystemExit(f"Unexpected public file: {rel}")
        files.append(rel)
    check_report((DIST / "evidence/settlements.json").read_text(encoding="ascii"))
    if digest(DIST / "evidence/settlements.json") != digest(ROOT / "public/evidence/settlements.json"):
        raise SystemExit("Rebuild the website with the current summary.")
    for name in ("index.html", "demo/index.html", "downloads/index.html", "proof/index.html", "engine/pusaka_bg.wasm",
                 "licenses/web.md", "licenses/engine.txt", "engine/worker.js", "engine/pusaka.js"):
        if name not in files:
            raise SystemExit(f"Missing public file: {name}")
    release = list(packages(args.packages))
    out.mkdir(parents=True)
    for name in files:
        (out / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(DIST / name, out / name)
    for archive, checksum, item in release:
        dest = out / "downloads" / archive.name
        shutil.copyfile(archive, dest)
        shutil.copyfile(checksum, out / "downloads" / checksum.name)
        if digest(dest) != item["sha256"]:
            raise SystemExit("Staged file differs from the reviewed package.")
    manifest = out / "downloads/manifest.json"
    manifest.write_text(json.dumps([r[2] for r in release], indent=2) + "\n", encoding="ascii", newline="\n")
    config = json.loads((ROOT / "vercel.json").read_text(encoding="utf-8"))
    config.update(framework=None, buildCommand=None, installCommand=None, outputDirectory=None)
    (out / "vercel.json").write_text(json.dumps(config, indent=2) + "\n", encoding="ascii")
    print(f"Prepared {len(files)} static files and {len(release)} checked archives.")


if __name__ == "__main__":
    main()
