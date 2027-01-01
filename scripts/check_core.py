"""Run the optional interoperability test on Linux or Windows with WSL2."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
LINUX_ARCHIVE_SHA256 = "f7c0ca22899e6a157fd61d0e140ba67b8c69c5a60d5bad19c6d2269adc6973fa"


def linux_path(path):
    path = path.resolve()
    if os.name == "nt":
        if len(path.drive) != 2:
            raise SystemExit("Use a WSL-mounted drive for the build and temporary files.")
        return "/mnt/" + path.drive[0].lower() + path.as_posix()[2:]
    return str(path)


def build():
    command = [
        "cargo", "test", "--locked", "--lib", "-p", "pusaka-engine",
        "--features", "mainnet,vault", "--no-run", "--message-format=json-render-diagnostics",
    ]
    env = os.environ.copy()
    if os.name == "nt":
        command.extend(["--target", "x86_64-unknown-linux-musl"])
        env["CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER"] = "rust-lld"
    result = subprocess.run(command, cwd=ROOT / "src-tauri", env=env, check=True,
                            stdout=subprocess.PIPE, text=True, encoding="utf-8")
    for line in result.stdout.splitlines():
        item = json.loads(line)
        if item.get("executable") and item["target"]["name"] == "pusaka_engine":
            return linux_path(Path(item["executable"]))
    raise SystemExit("Cargo did not report the engine test executable.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="Official Core 2.1.0 Linux x86-64 tar.gz")
    parser.add_argument("--distribution", help="WSL distribution name on Windows")
    parser.add_argument("--system", action="store_true", help="Use the WSL system environment")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="pusaka-core-") as folder:
        binary = Path(folder) / "parano1d"
        with args.archive.open("rb") as handle:
            if hashlib.file_digest(handle, "sha256").hexdigest() != LINUX_ARCHIVE_SHA256:
                raise SystemExit("Expected the official Core 2.1.0 Linux x86-64 archive.")
            handle.seek(0)
            with tarfile.open(fileobj=handle, mode="r:gz") as archive:
                item = archive.getmember("parano1d")
                if not item.isfile():
                    raise SystemExit("Expected a regular Core executable.")
                with archive.extractfile(item) as source, binary.open("xb") as dest:
                    shutil.copyfileobj(source, dest)
        binary.chmod(0o700)
        test = build()
        command = []
        if os.name == "nt":
            command.append("wsl.exe")
            if args.system:
                command.append("--system")
            if args.distribution:
                command.extend(["-d", args.distribution])
            command.extend(["--cd", "/tmp", "--exec"])
        command.extend([
            "unshare", "-Urn", "bash", "-c",
            'set -eu; ip link set lo up; export PUSAKA_CORE="$1"; '
            'exec "$2" --ignored --exact node::live::real_node --nocapture',
            "pusaka-check", linux_path(binary), test,
        ])
        completed = subprocess.run(command, stdout=subprocess.PIPE, text=True, check=False,
                                   encoding="utf-8", timeout=360)
        print(completed.stdout, end="")
        if completed.returncode or "1 passed" not in completed.stdout:
            raise SystemExit("The isolated Core check did not pass.")


if __name__ == "__main__":
    main()
