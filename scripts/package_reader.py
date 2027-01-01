"""Build a portable practice reader archive with its instructions and notices."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
TAURI = ROOT / "src-tauri"


def notices(metadata):
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    todo = [key for key, p in packages.items() if p["name"] == "pusaka-engine"]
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
    items = []
    for key in sorted(seen):
        package = packages[key]
        name = package["name"]
        if name == "pusaka-engine" or name.startswith("noid_"):
            continue
        folder = Path(package["manifest_path"]).parent
        files = sorted(p for p in folder.iterdir()
                       if p.name.lower().startswith(("license", "notice", "copying")) and p.is_file())
        if not files:
            raise SystemExit(f"Review the license for {name} before distributing it.")
        items.append(f'{name} {package["version"]} ({package["license"]})')
        items.append(f'https://crates.io/crates/{name}/{package["version"]}')
        for file in files:
            items.append(file.read_text(encoding="utf-8").strip())
    return "\n\n".join(items).encode("utf-8")


def main():
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("--target", help="Cargo target triple. Defaults to the current host.")
    arg.add_argument("--output", type=Path, required=True, help="Directory for the archive and checksum")
    args = arg.parse_args()
    host = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
    target = args.target or host
    if "windows" not in target and "linux" not in target:
        raise SystemExit("Only Windows and Linux readers have a packaging profile.")
    command = ["cargo", "build", "--locked", "--release", "-p", "pusaka-engine", "--bin", "pusaka"]
    if args.target:
        command.extend(["--target", target])
    subprocess.run(command, cwd=TAURI, check=True)
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target,
    ], cwd=TAURI))
    windows = "windows" in target
    executable = "pusaka.exe" if windows else "pusaka"
    binary = Path(metadata["target_directory"]) / (args.target or "") / "release" / executable
    if target == host:
        result = json.loads(subprocess.check_output([binary, "demo"], timeout=60))
        if result["source"] != "simulation" or result["recipient_payout_micronoid"] != "39920000":
            raise SystemExit("Release smoke test failed.")
    docs = {f"docs/{file.name}": file for file in sorted((ROOT / "docs").glob("*.md"))}
    files = {executable: binary, "README.md": ROOT / "README.md", **docs}
    for name in ("NOTICE", "LICENSE"):
        relative = f"third-party/parano1d/{name}"
        files[relative] = ROOT / relative
    version = next(p["version"] for p in metadata["packages"] if p["name"] == "pusaka-engine")
    directory = f"pusaka-reader-{version}-{target}"
    args.output.mkdir(parents=True, exist_ok=True)
    archive = args.output / (directory + (".zip" if windows else ".tar.gz"))
    third_party = notices(metadata)
    start = f"""Pusaka {version} | Practice reader for {target}

Open a terminal in this folder. Run ./{executable} demo
To write a disposable kit, run ./{executable} issue practice

Never use a personal key or real funds. Keep the four cards separate.
The printable PDF contains the entire set. No account or server is required.
See docs/READER.md and docs/SECURITY.md before sharing any files.
Source and build scripts are at https://github.com/astrorehan/pusaka-parano1d
"""
    extras = {"START.txt": start.encode(), "third-party/reader-licenses.txt": third_party}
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
    with archive.with_name(archive.name + ".sha256").open("x", encoding="ascii") as checksum:
        checksum.write(f"{digest}  {archive.name}\n")
    print(f"Packaged {archive.name} on {platform.system()} with SHA-256 {digest}")


if __name__ == "__main__":
    main()
