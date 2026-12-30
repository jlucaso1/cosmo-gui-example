"""Exercise the embedded display selection without launching AppKit."""

from pathlib import Path
import runpy
import socket
import subprocess
import tempfile

build = runpy.run_path(str(Path(__file__).with_name("build-darling.py")))
policy = build["CPU_DISPLAY"]
assert policy in build["prelude"](False)
assert policy not in build["prelude"](True)

with tempfile.TemporaryDirectory() as root, socket.socket(socket.AF_UNIX) as local:
    local.bind(f"{root}/X7")
    script = policy.replace("/Volumes/SystemRoot/tmp/.X11-unix", root)
    script += 'printf "%s" "$DARLING_APPKIT_BACKEND"'
    for display, wayland, override, expected in [
        (":7", "wayland-0", "", "x11"),
        (":7.0", "wayland-0", "", "x11"),
        (":7", "wayland-0", "wayland", "wayland"),
        (":7", "", "", ""),
        (":8", "wayland-0", "", ""),
        ("remote:7", "wayland-0", "", ""),
        ("", "wayland-0", "", ""),
    ]:
        env = dict(DISPLAY=display, WAYLAND_DISPLAY=wayland, DARLING_APPKIT_BACKEND=override)
        actual = subprocess.check_output(["sh", "-ec", script], env=env, text=True)
        assert actual == expected, (env, expected, actual)
