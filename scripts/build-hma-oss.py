#!/usr/bin/env python3
"""Fetches the pinned HMA-OSS release archive and stages it into module/hma-oss.

The staged archive is repacked without the upstream manager app: Sky
Integrity Suite manages HMA-OSS from its own WebUI, so `manager.apk` and
its install step are dropped and the module action button points there.
"""

import argparse
import hashlib
import json
import shutil
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COMPONENT = ROOT / "components/hma-oss"

REMOVED_ENTRIES = {"manager.apk", "customize.d/35-install-manager-app.sh"}
ACTION_SCRIPT = b"""#!/system/bin/sh

MODDIR="${0%/*}"

# Refresh the module description from the live service status.
[ -f "$MODDIR/update_desc.sh" ] && sh "$MODDIR/update_desc.sh" >/dev/null 2>&1

echo "- Manage HMA-OSS from the Sky Integrity Suite WebUI:"
echo "  open Sky Integrity Suite and choose Hide My Applist."
"""


def _drop_lines(data, needle):
    return b"\n".join(
        line for line in data.split(b"\n") if needle.encode() not in line
    )


def _verify_script(data, transformed):
    """Drops removed entries and rehashes every entry the repack changed."""
    lines = []
    for line in data.decode().splitlines():
        if "manager.apk" in line or "35-install-manager-app" in line:
            continue
        if line.startswith("do_verify "):
            parts = line.split()
            if len(parts) == 3 and parts[1] in transformed:
                digest = hashlib.sha256(transformed[parts[1]]).hexdigest()
                line = f"do_verify {parts[1]} {digest}"
        lines.append(line)
    return ("\n".join(lines) + "\n").encode()


def _transform(name, data):
    if name == "action.sh":
        return ACTION_SCRIPT
    if name == "customize.sh":
        return _drop_lines(data, "35-install-manager-app")
    return data


def repack(archive_path):
    """Rewrites the staged archive without the manager app entries."""
    with zipfile.ZipFile(archive_path) as source:
        infos = [info for info in source.infolist() if info.filename not in REMOVED_ENTRIES]
        transformed = {
            info.filename: _transform(info.filename, source.read(info.filename))
            for info in infos
        }
    verify_name = "customize.d/00-verify-resources.sh"
    if verify_name in transformed:
        transformed[verify_name] = _verify_script(transformed[verify_name], transformed)
    entries = [(info, transformed[info.filename]) for info in infos]
    staged = archive_path.with_suffix(".repacked.zip")
    with zipfile.ZipFile(staged, "w", zipfile.ZIP_DEFLATED) as dest:
        for info, data in entries:
            copied = zipfile.ZipInfo(info.filename, info.date_time)
            copied.compress_type = info.compress_type
            copied.external_attr = info.external_attr
            copied.internal_attr = info.internal_attr
            copied.create_system = info.create_system
            dest.writestr(copied, data)
    shutil.move(staged, archive_path)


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
    repack(dest_zip)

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
                "upstream_sha256": release["sha256"],
                "manager_app": "removed; managed by the Sky Integrity Suite WebUI",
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
