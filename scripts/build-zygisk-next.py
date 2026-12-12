#!/usr/bin/env python3
"""Fetches the pinned ZygiskNext release archive and stages it into module/zygisk-next."""

import hashlib
import json
import shutil
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COMPONENT = ROOT / "components/zygisk-next"


def main():
    release = json.loads((COMPONENT / "release.json").read_text())
    url = release["url"]

    payload = ROOT / "module/zygisk-next"
    if payload.exists():
        shutil.rmtree(payload)
    payload.mkdir(parents=True, exist_ok=True)

    dest_zip = payload / "zygisk-next.zip"
    request = urllib.request.Request(url, headers={"User-Agent": "Sky-Integrity-Suite"})
    with urllib.request.urlopen(request, timeout=120) as response, dest_zip.open("wb") as out:
        shutil.copyfileobj(response, out)

    with zipfile.ZipFile(dest_zip) as archive:
        if archive.testzip() is not None:
            raise SystemExit("Downloaded ZygiskNext archive failed CRC check")

    notices = ROOT / "module/licenses/zygisk-next"
    if notices.exists():
        shutil.rmtree(notices)
    notices.mkdir(parents=True, exist_ok=True)
    shutil.copy2(COMPONENT / "README.md", notices / "README.md")

    (payload / "build.json").write_text(
        json.dumps(
            {
                "tag": release["tag"],
                "asset": release["asset"],
                "files": {
                    dest_zip.relative_to(ROOT / "module").as_posix(): hashlib.sha256(dest_zip.read_bytes()).hexdigest()
                },
            },
            indent=2,
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
