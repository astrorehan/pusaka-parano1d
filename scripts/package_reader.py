"""Package one Pusaka tool with its instructions, dependency notices and checksum."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import tarfile
import zipfile

from stage_site import check_report

ROOT = Path(__file__).resolve().parents[1]
TAURI = ROOT / "src-tauri"


def notices(metadata, entry="pusaka-engine"):
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    todo = [key for key, p in packages.items() if p["name"] == entry]
    if len(todo) != 1:
        raise SystemExit(f"Expected one Cargo package named {entry}.")
    seen = set()
    while todo:
        key = todo.pop()
        if key in seen:
            continue
        seen.add(key)
        todo.extend(dep["pkg"] for dep in nodes[key]["deps"]
                    if any(item["kind"] is None for item in dep["dep_kinds"]))
    if any(packages[key]["name"] == "noid_gkr" for key in seen):
        raise SystemExit("Refusing to include the optional proof test in the reader.")
    groups = {}
    for key in sorted(seen):
        package = packages[key]
        name = package["name"]
        if name in ("pusaka-engine", "pusaka-parano1d") or name.startswith("noid_"):
            continue
        folder = Path(package["manifest_path"]).parent
        files = sorted(p for p in folder.iterdir()
                       if p.name.lower().startswith(("license", "licence", "notice", "copying")) and p.is_file())
        if not files and entry == "pusaka-parano1d":
            saved = "webview2-com" if name == "webview2-com-sys" else name
            license_path = ROOT / "third-party/desktop" / f"{saved}.txt"
            if license_path.is_file():
                files.append(license_path)
        if not files:
            raise SystemExit(f"Review the license for {name} before distributing it.")
        identity = (f'{name} {package["version"]} ({package["license"]})\n'
                    f'https://crates.io/crates/{name}/{package["version"]}')
        if "MPL-2.0" in (package["license"] or ""):
            identity += f'\nUnmodified source: https://crates.io/api/v1/crates/{name}/{package["version"]}/download'
        text = "\n\n".join(file.read_text(encoding="utf-8").strip() for file in files)
        groups.setdefault("\n".join(line.rstrip() for line in text.splitlines()), []).append(identity)
    items = ["\n".join(sorted(names)) + "\n\n" + text for text, names in groups.items()]
    items.sort()
    return "\n\n".join(items).encode("utf-8")


def main():
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("--kind", choices=["reader", "mainnet", "vault", "desktop"], default="reader")
    arg.add_argument("--target", help="Cargo target triple. Defaults to the current host.")
    arg.add_argument("--output", type=Path, required=True, help="Directory for the archive and checksum")
    args = arg.parse_args()
    host = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
    target = args.target or host
    if "windows" not in target and "linux" not in target:
        raise SystemExit("Only Windows and Linux readers have a packaging profile.")
    desktop = args.kind == "desktop"
    if desktop and (args.target or host != "x86_64-pc-windows-gnu"):
        raise SystemExit("The desktop package requires the Windows x64 GNU host.")
    name = {"reader": "pusaka", "desktop": "pusaka-parano1d"}.get(args.kind, f"pusaka-{args.kind}")
    feature = [] if args.kind in ("desktop", "reader") else ["--features", args.kind]
    command = ["cargo", "build", "--locked", "--release", "-p", "pusaka-engine", "--bin", name, *feature]
    if args.target:
        command.extend(["--target", target])
    if desktop:
        subprocess.run([shutil.which("npm.cmd") or "npm", "run", "desktop:build", "--", "--ci"],
                       cwd=ROOT, check=True)
    else:
        subprocess.run(command, cwd=TAURI, check=True)
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target,
        *feature,
    ], cwd=TAURI if desktop else TAURI / "engine"))
    windows = "windows" in target
    executable = name + (".exe" if windows else "")
    binary = Path(metadata["target_directory"]) / (args.target or "") / "release" / executable
    if target == host and args.kind == "reader":
        result = json.loads(subprocess.check_output([binary, "demo"], timeout=60))
        if result["source"] != "simulation" or result["recipient_payout_micronoid"] != "39920000":
            raise SystemExit("Release smoke test failed.")
    elif target == host and not desktop:
        usage = subprocess.check_output([binary, "--help"], timeout=30)
        if name.encode() not in usage:
            raise SystemExit("Unexpected CLI entry point.")
    docs = {f"docs/{file.name}": file for file in sorted((ROOT / "docs").glob("*.md"))}
    docs["docs/mainnet-preflight.json"] = ROOT / "docs" / "mainnet-preflight.json"
    summary = "public/evidence/settlements.json"
    check_report((ROOT / summary).read_text(encoding="ascii"))
    docs[summary] = ROOT / summary
    files = {executable: binary, "README.md": ROOT / "README.md", **docs}
    if desktop:
        loader = binary.with_name("WebView2Loader.dll")
        # Microsoft.Web.WebView2 1.0.3800.47, build/native/x64, byte-for-byte.
        if hashlib.sha256(loader.read_bytes()).hexdigest() != "86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5":
            raise SystemExit("Review the WebView2 loader and notices before release.")
        files[loader.name] = loader
        for item in ("LICENSE", "NOTICE"):
            path = f"third-party/desktop/webview2-{item}.txt"
            files[path] = ROOT / path
        for item in ("Pusaka.txt", "web.md", "Geist.txt", "Geist-Mono.txt", "Fraunces.txt"):
            files[f"third-party/web/{item}"] = ROOT / "dist/licenses" / item
    if windows and args.kind == "mainnet":
        files["scripts/pilot-core.ps1"] = ROOT / "scripts/pilot-core.ps1"
    for name in ("NOTICE", "LICENSE"):
        relative = f"third-party/parano1d/{name}"
        files[relative] = ROOT / relative
    version = next(p["version"] for p in metadata["packages"] if p["name"] == "pusaka-engine")
    directory = f"pusaka-{args.kind}-{version}-{target}"
    args.output.mkdir(parents=True, exist_ok=True)
    archive = args.output / (directory + (".zip" if windows else ".tar.gz"))
    third_party = notices(metadata, "pusaka-parano1d" if desktop else "pusaka-engine")
    start = f"""Pusaka {version} | Practice reader for {target}

Open a terminal in this folder. Run ./{executable} demo
To write a disposable kit, run ./{executable} issue practice

Never use a personal key or real funds. Keep the four cards separate.
The printable PDF contains the entire set. No account or server is required.
See docs/READER.md and docs/SECURITY.md before sharing any files.
Source and build scripts are at https://github.com/astrorehan/pusaka-parano1d
"""
    if desktop:
        start = f"""Pusaka {version} | Windows desktop for {target}

Extract the entire folder. Keep WebView2Loader.dll beside {executable}.
Use Windows with the Microsoft Edge WebView2 Runtime installed.
Open {executable} to practice recovery or inspect two local Core nodes.
This program cannot request payments. Never fund a practice address.
The pilot is unsigned and has no independent security audit.
See docs/INTEGRATION.md and docs/SECURITY.md for instructions.
"""
    elif args.kind == "mainnet":
        start = f"""Pusaka {version} | MAINNET pilot for {target}

Read docs/MAINNET.md and docs/SECURITY.md before using this program.
Start with ./{executable} health and a separate Core wallet.
The --submit option can spend real NOID. Never fund a practice address.
This build is unsigned and has no independent security audit.
"""
    elif args.kind == "vault":
        start = f"""Pusaka {version} | OFFLINE vault pilot for {target}

Read docs/VAULT.md and docs/SECURITY.md before using this program.
Use a trusted, disconnected computer and a dedicated pilot wallet.
Do not use the vault as your only backup. Never share a complete kit.
This build is unsigned and has no independent security audit.
"""
    extras = {"START.txt": start.encode(), f"third-party/{args.kind}-licenses.txt": third_party}
    if windows:
        with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED) as output:
            for relative, source in files.items():
                output.write(source, f"{directory}/{relative}")
            for relative, data in extras.items():
                output.writestr(f"{directory}/{relative}", data)
    else:
        import io
        with tarfile.open(archive, "x:gz") as output:
            for relative, source in files.items():
                info = output.gettarinfo(str(source), arcname=f"{directory}/{relative}")
                info.uname, info.gname, info.uid, info.gid = "", "", 0, 0
                info.mode = 0o755 if relative == executable else 0o644
                with source.open("rb") as handle:
                    output.addfile(info, handle)
            for relative, data in extras.items():
                info = tarfile.TarInfo(f"{directory}/{relative}")
                info.size = len(data)
                output.addfile(info, io.BytesIO(data))
    with archive.open("rb") as handle:
        digest = hashlib.file_digest(handle, "sha256").hexdigest()
    with archive.with_name(archive.name + ".sha256").open("x", encoding="ascii", newline="\n") as checksum:
        checksum.write(f"{digest}  {archive.name}\n")
    print(f"Packaged {archive.name} on {platform.system()} with SHA-256 {digest}")


if __name__ == "__main__":
    main()
