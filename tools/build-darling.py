#!/usr/bin/env python3
"""Build one executable for Linux, Windows, Apple silicon and Darling."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

APP = "cosmo-gui-example"
TARGET = Path("target")
DARWIN = "x86_64-apple-darwin"

# Cosmopolitan cannot dlopen AppKit on Intel macOS. Only that host needs
# the Mach-O image. Run it from a private directory and keep the APE intact.
PRELUDE = r'''if [ -d /Applications ] && [ "$(uname -sm)" = "Darwin x86_64" ]; then
  p=$(mktemp -d "${TMPDIR:-/tmp}/cosmo.XXXXXXXX") || exit 1
  trap 'rm -f "$p/app"; rmdir "$p"' EXIT
%(display)s  /usr/bin/unzip -p "$0" macos-x86_64 >"$p/app" && chmod 700 "$p/app" && "$p/app" "$@"
  exit $?
fi'''


# At fractional Wayland scales Darling rounds the backing scale up to a
# whole number and resamples the CPU bitmap. Prefer a local XWayland socket
# for pixel-sized CPU windows. Metal keeps Darling's own backend selection.
CPU_DISPLAY = r'''  if [ -n "$WAYLAND_DISPLAY" ] && [ -z "$DARLING_APPKIT_BACKEND" ]; then
    case "$DISPLAY" in
      :[0-9]*)
        d=${DISPLAY#:}
        if [ -S "/Volumes/SystemRoot/tmp/.X11-unix/X${d%%.*}" ]; then
          export DARLING_APPKIT_BACKEND=x11
        fi
        ;;
    esac
  fi
'''


def prelude(gpu):
    return PRELUDE % {"display": "" if gpu else CPU_DISPLAY}


def build_native(features):
    default = Path("/opt/darling/libexec/darling")
    if not default.is_dir():
        default = Path("/usr/libexec/darling")
    sdk = Path(os.environ.get("DARLING_ROOT", default)).resolve()
    linker = shutil.which("ld64.lld")
    if not linker or not (sdk / "System/Library/Frameworks/AppKit.framework").is_dir():
        raise SystemExit("Install lld and Darling with AppKit or set DARLING_ROOT.")
    subprocess.run([
        "cargo", "rustc", "--locked", *features, "--release", "--target", DARWIN,
        "-Zbuild-std=std,panic_abort", "--bin", APP, "--",
        "-C", "linker=clang", "-C", f"link-arg=--target={DARWIN}",
        "-C", f"link-arg=--ld-path={linker}",
        "-C", "link-arg=-Wl,-platform_version,macos,12.0,12.0",
    ], env=dict(os.environ, SDKROOT=str(sdk), MACOSX_DEPLOYMENT_TARGET="12.0"), check=True)
    return TARGET / DARWIN / "release" / APP


def embed(ape, native):
    # Rebuild the ZIP from its first local record. Appending with zipfile
    # alone changes the UTF-8 flags of the existing central directory.
    with zipfile.ZipFile(ape) as archive:
        entries = [(item, archive.read(item)) for item in archive.infolist()]
    with ape.open("r+b") as stream:
        stream.seek(min(item.header_offset for item, _ in entries))
        stream.truncate()
        with zipfile.ZipFile(stream, "w") as archive:
            for item, data in entries:
                archive.writestr(item, data)
            archive.write(native, "macos-x86_64", compress_type=zipfile.ZIP_DEFLATED)


def main():
    os.chdir(Path(__file__).resolve().parents[1])
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gpu", action="store_true", help="use Metal on macOS and Vulkan elsewhere")
    gpu = parser.parse_args().gpu
    features = ["--features", "gpu"] if gpu else []
    suffix = "-gpu" if gpu else ""
    output = TARGET / "cosmo" / f"{APP}-universal{suffix}.com"
    native = build_native(features)
    subprocess.run(["cargo", "cosmo", "build", "--fat", *features], check=True)
    cache = Path(os.environ.get("COSMO_CACHE_DIR", Path.home() / ".cache/cosmo-rs"))
    tools = cache / "cosmocc-4.0.2/bin"
    with tempfile.TemporaryDirectory(dir=output.parent) as work:
        ape = Path(work) / output.name
        subprocess.run([
            "sh", tools / "apelink", "-S", prelude(gpu), "-o", ape,
            "-l", tools / "ape-x86_64.elf", "-l", tools / "ape-aarch64.elf",
            "-M", tools / "ape-m1.c",
            TARGET / "x86_64-unknown-linux-cosmo/release" / f"{APP}.com.dbg",
            TARGET / "aarch64-unknown-linux-cosmo/release" / f"{APP}.com.dbg",
        ], check=True)
        embed(ape, native)
        ape.replace(output)
    print(f"{output} ({output.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
