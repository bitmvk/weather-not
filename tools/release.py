import argparse
import getpass
import os
import subprocess
import sys
import zipfile
from pathlib import Path

import design_pictures

PROJECT = Path(__file__).resolve().parent.parent
FLAGS_THAT_CARGO_ADDS_TO_ITS_CONFIG = "CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS"


def private_folders() -> dict[Path, str]:
    home = Path.home()
    cargo = Path(os.environ.get("CARGO_HOME", home / ".cargo"))
    rustup = Path(os.environ.get("RUSTUP_HOME", home / ".rustup"))
    return {home: "/home", PROJECT: "/weather-not", cargo: "/cargo", rustup: "/rustup"}


def build(folder: Path) -> Path:
    remaps = [f"--remap-path-prefix={private}={public}" for private, public in private_folders().items()]
    flags = " ".join([os.environ.get(FLAGS_THAT_CARGO_ADDS_TO_ITS_CONFIG, ""), *remaps]).strip()
    command = ["rune", "android", "build", "--release", "--compact", "--abi", "arm64-v8a", "-o", str(folder)]
    environment = os.environ | {FLAGS_THAT_CARGO_ADDS_TO_ITS_CONFIG: flags}
    subprocess.run(command, cwd=PROJECT, env=environment, check=True)
    return folder / "weather-not-arm64-v8a.apk"


def private_words() -> set[str]:
    return {getpass.getuser().lower(), *(str(folder).lower() for folder in private_folders())}


def encodings(word: str) -> list[bytes]:
    return [word.encode(encoding) for encoding in ("utf-8", "utf-16-le", "utf-16-be")]


def places_that_give_the_builder_away(apk: Path) -> list[str]:
    with zipfile.ZipFile(apk) as archive:
        parts = {name: name.encode() + b"\n" + archive.read(name) for name in archive.namelist()}
    parts["the APK itself, with its signature"] = apk.read_bytes()
    return [
        f"{name}: {word} {found} times"
        for name, content in parts.items()
        for word in sorted(private_words())
        for found in [sum(content.lower().count(code) for code in encodings(word))]
        if found
    ]


def main() -> None:
    arguments = argparse.ArgumentParser()
    arguments.add_argument("folder", type=Path)
    arguments.add_argument("--only-check", action="store_true")
    chosen = arguments.parse_args()
    folder = chosen.folder.resolve()
    if not chosen.only_check:
        design_pictures.stop_if_out_of_date()
    apk = folder if chosen.only_check else build(folder)
    if places := places_that_give_the_builder_away(apk):
        sys.exit("The APK gives away who built it:\n" + "\n".join(places))
    print(f"{apk}: {apk.stat().st_size} bytes, nothing about its builder in it")


if __name__ == "__main__":
    main()
