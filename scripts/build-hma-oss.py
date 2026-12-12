#!/usr/bin/env python3
"""Fetches the pinned HMA-OSS release archive and stages it into module/hma-oss."""

import argparse
import hashlib
import json
import shutil
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COMPONENT = ROOT / "components/hma-oss"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def download(url, dest):
    request = urllib.request.Request(url, headers={"User-Agent": "Sky-Integrity-Suite"})
    with urllib.request.urlopen(request, timeout=120) as response, dest.open("wb") as out:
        shutil.copyfileobj(response, out)


def validate(archive_path, release):
    if digest(archive_path) != release["sha256"]:
        raise SystemExit("HMA-OSS archive hash mismatch")
    with zipfile.ZipFile(archive_path) as archive:
        if archive.testzip() is not None:
            raise SystemExit("HMA-OSS archive failed CRC check")
        properties = {}
        for line in archive.read("module.prop").decode().splitlines():
            if "=" in line and not line.lstrip().startswith("#"):
                key, value = line.split("=", 1)
                properties[key.strip()] = value.strip()
    if (
        properties.get("id") != "hma_oss_zygisk"
        or properties.get("version") != release["tag"]
    ):
        raise SystemExit("HMA-OSS archive does not match the pinned release")


def main():
    parser = argparse.ArgumentParser(
        description="Fetch HMA-OSS and stage module/hma-oss."
    )
    parser.add_argument(
        "--zip",
        type=Path,
        help="Use a local release archive instead of downloading the pinned asset.",
    )
    args = parser.parse_args()

    release = json.loads((COMPONENT / "release.json").read_text())

    payload = ROOT / "module/hma-oss"
    if payload.exists():
        shutil.rmtree(payload)
    payload.mkdir(parents=True, exist_ok=True)

    dest_zip = payload / "hma-oss-zygisk.zip"
    if args.zip:
        shutil.copy2(args.zip, dest_zip)
    else:
        download(release["url"], dest_zip)
    validate(dest_zip, release)

    notices = ROOT / "module/licenses/hma-oss"
    if notices.exists():
        shutil.rmtree(notices)
    notices.mkdir(parents=True, exist_ok=True)
    for name in ["LICENSE.md", "CREDITS.md"]:
        shutil.copy2(COMPONENT / name, notices / name)

    (payload / "build.json").write_text(
        json.dumps(
            {
                "tag": release["tag"],
                "asset": release["asset"],
                "source_commit": release["commit"],
                "files": {
                    dest_zip.relative_to(ROOT / "module").as_posix(): digest(dest_zip)
                },
            },
            indent=2,
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
