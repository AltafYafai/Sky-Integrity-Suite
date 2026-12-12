#!/usr/bin/env python3
"""Builds the vendored HMA-OSS component and stages its Zygisk module into module/hma-oss."""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ENGINE = ROOT / "components/hma-oss"

SUBMODULES = [
    ("external/AndroidVMTools", "https://github.com/aerath-stuff/AndroidVMTools"),
]


def run(*command, cwd=ROOT, env=None):
    subprocess.run([str(part) for part in command], cwd=cwd, env=env, check=True)


def ensure_submodules():
    for rel, url in SUBMODULES:
        dest = ENGINE / rel
        if dest.is_dir() and any(dest.iterdir()):
            continue
        if dest.exists():
            shutil.rmtree(dest)
        dest.parent.mkdir(parents=True, exist_ok=True)
        run("git", "clone", "--depth", "1", url, str(dest))


def main():
    parser = argparse.ArgumentParser(description="Build HMA-OSS and stage module/hma-oss.")
    parser.add_argument("--sdk", default=os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT"))
    args = parser.parse_args()

    ensure_submodules()

    local_props = ENGINE / "local.properties"
    if not local_props.exists():
        local_props.write_text("officialBuild=false\n")

    env = os.environ.copy()
    if args.sdk:
        env["ANDROID_HOME"] = args.sdk

    wrapper = ENGINE / "gradlew"
    gradle_cmd = [wrapper.with_suffix(".bat")] if os.name == "nt" else ["sh", wrapper]
    run(*gradle_cmd, "--no-daemon", "prebuild", ":app:assembleRelease", ":zygote:assembleRelease", cwd=ENGINE, env=env)

    zips = sorted((ENGINE / "zygote/build/outputs/magisk/release").glob("*.zip"))
    if not zips:
        raise SystemExit("Missing HMA-OSS release Zygisk zip")
    built_zip = zips[0]

    payload = ROOT / "module/hma-oss"
    if payload.exists():
        shutil.rmtree(payload)
    payload.mkdir(parents=True, exist_ok=True)

    dest_zip = payload / "hma-oss-zygisk.zip"
    shutil.copy2(built_zip, dest_zip)

    notices = ROOT / "module/licenses/hma-oss"
    if notices.exists():
        shutil.rmtree(notices)
    notices.mkdir(parents=True, exist_ok=True)
    for name in ["LICENSE.md", "CREDITS.md"]:
        shutil.copy2(ENGINE / name, notices / name)

    (payload / "build.json").write_text(
        json.dumps(
            {
                "files": {
                    dest_zip.relative_to(ROOT / "module").as_posix(): hashlib.sha256(dest_zip.read_bytes()).hexdigest()
                }
            },
            indent=2,
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
