#!/usr/bin/env python3
"""Fetches the pinned zygisk-detach release archive and stages it into module/zygisk-detach.

The archive is installed verbatim as a companion module (like ZygiskNext):
its own customize.sh sets up the KernelSU profile for the Play Store and
its WebUI stays available from the root manager. The SHA-256 pinned in
release.json is verified against the download before staging.
"""

import hashlib
import json
import shutil
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COMPONENT = ROOT / "components/zygisk-detach"


def main():
    release = json.loads((COMPONENT / "release.json").read_text())

    payload = ROOT / "module/zygisk-detach"
    if payload.exists():
        shutil.rmtree(payload)
    payload.mkdir(parents=True, exist_ok=True)

    dest_zip = payload / "zygisk-detach.zip"
    request = urllib.request.Request(release["url"], headers={"User-Agent": "Sky-Integrity-Suite"})
    with urllib.request.urlopen(request, timeout=120) as response, dest_zip.open("wb") as out:
        shutil.copyfileobj(response, out)

    digest = hashlib.sha256(dest_zip.read_bytes()).hexdigest()
    if digest != release["sha256"]:
        raise SystemExit(f"zygisk-detach archive digest mismatch: {digest} != {release['sha256']}")
    with zipfile.ZipFile(dest_zip) as archive:
        if archive.testzip() is not None:
            raise SystemExit("Downloaded zygisk-detach archive failed CRC check")
        if "module.prop" not in archive.namelist() or "zygisk/arm64-v8a.so" not in archive.namelist():
            raise SystemExit("Downloaded zygisk-detach archive is missing its module payload")

    notices = ROOT / "module/licenses/zygisk-detach"
    if notices.exists():
        shutil.rmtree(notices)
    notices.mkdir(parents=True, exist_ok=True)
    shutil.copy2(COMPONENT / "LICENSE", notices / "LICENSE")

    (payload / "build.json").write_text(
        json.dumps(
            {
                "tag": release["tag"],
                "asset": release["asset"],
                "files": {
                    dest_zip.relative_to(ROOT / "module").as_posix(): digest
                },
            },
            indent=2,
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
