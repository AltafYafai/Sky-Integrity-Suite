#!/usr/bin/env python3
"""Builds the vendored TEESimulator component and stages its payload into module/teesimulator."""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ENGINE = ROOT / "components/teesimulator"

SUBMODULES = [
    ("third_party/lsplt", "https://github.com/JingMatrix/LSPlt", None),
    ("third_party/keymint", "https://android.googlesource.com/platform/system/keymint", "android17-release"),
    ("third_party/interfaces", "https://android.googlesource.com/platform/hardware/interfaces", "android17-release"),
    ("third_party/frameworks-native", "https://android.googlesource.com/platform/frameworks/native", "android17-release"),
    ("third_party/boringssl", "https://boringssl.googlesource.com/boringssl", None),
]


def run(*command, cwd=ROOT, env=None):
    subprocess.run([str(part) for part in command], cwd=cwd, env=env, check=True)


def ensure_third_party():
    for rel, url, branch in SUBMODULES:
        dest = ENGINE / rel
        if dest.is_dir() and any(dest.iterdir()):
            continue
        if dest.exists():
            shutil.rmtree(dest)
        dest.parent.mkdir(parents=True, exist_ok=True)
        cmd = ["git", "clone", "--depth", "1"]
        if branch:
            cmd.extend(["--branch", branch])
        cmd.extend([url, str(dest)])
        run(*cmd)


def main():
    parser = argparse.ArgumentParser(description="Build TEESimulator and stage module/teesimulator.")
    parser.add_argument("--sdk", default=os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT"))
    parser.add_argument("--ndk-version", default="28.2.13676358")
    args = parser.parse_args()

    if not args.sdk:
        raise SystemExit("Set ANDROID_HOME / ANDROID_SDK_ROOT or pass --sdk")

    ensure_third_party()

    env = os.environ.copy()
    env["ANDROID_HOME"] = args.sdk
    env["ANDROID_NDK_HOME"] = str(Path(args.sdk) / "ndk" / args.ndk_version)

    wrapper = ENGINE / "gradlew"
    gradle_cmd = [wrapper.with_suffix(".bat")] if os.name == "nt" else ["sh", wrapper]
    run(*gradle_cmd, "--no-daemon", "prepareModuleFilesRelease", cwd=ENGINE, env=env)

    staged = ENGINE / "app/build/outputs/module/release"
    if not staged.is_dir():
        staged = ENGINE / "app/build/intermediates/module/release"
    # Fallback: locate the prepared module directory under app/build
    if not (staged / "classes.dex").is_file():
        candidates = list((ENGINE / "app/build").rglob("classes.dex"))
        staged_candidates = [c.parent for c in candidates if (c.parent / "stage.sh").is_file()]
        if not staged_candidates:
            raise SystemExit("Could not locate prepared TEESimulator release module files")
        staged = staged_candidates[0]

    payload = ROOT / "module/teesimulator"
    if payload.exists():
        shutil.rmtree(payload)
    payload.mkdir(parents=True, exist_ok=True)

    for name in ["classes.dex", "daemon", "stage.sh", "supervise.sh", "config.default.json"]:
        src = staged / name
        if not src.is_file():
            raise SystemExit(f"Missing TEESimulator artifact: {src}")
        shutil.copy2(src, payload / name)

    abi_src = staged / "arm64-v8a"
    if not abi_src.is_dir():
        raise SystemExit(f"Missing TEESimulator arm64-v8a directory: {abi_src}")
    shutil.copytree(abi_src, payload / "arm64-v8a")

    for exe in [
        payload / "daemon",
        payload / "stage.sh",
        payload / "supervise.sh",
        payload / "arm64-v8a/inject",
        payload / "arm64-v8a/teesim-uds",
    ]:
        if exe.exists():
            exe.chmod(0o755)

    sepolicy = staged / "sepolicy.rule"
    if sepolicy.is_file():
        shutil.copy2(sepolicy, ROOT / "module/sepolicy.rule")

    notices = ROOT / "module/licenses/teesimulator"
    if notices.exists():
        shutil.rmtree(notices)
    notices.mkdir(parents=True, exist_ok=True)
    for name in ["LICENSE", "NOTICE"]:
        shutil.copy2(ENGINE / name, notices / name)

    artifacts = sorted(p for p in payload.rglob("*") if p.is_file())
    (payload / "build.json").write_text(
        json.dumps(
            {
                "files": {
                    p.relative_to(ROOT / "module").as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                    for p in artifacts
                }
            },
            indent=2,
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
