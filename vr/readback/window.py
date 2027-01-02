"""Run a separate Windows resize check on the instrumented desktop benchmark."""
import ctypes as c
from ctypes import wintypes as w
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

user = c.WinDLL("user32", use_last_error=True)
user.FindWindowW.restype = w.HWND
user.FindWindowW.argtypes = [w.LPCWSTR, w.LPCWSTR]
user.GetWindowThreadProcessId.argtypes = [w.HWND, c.POINTER(w.DWORD)]
user.SetWindowPos.argtypes = [w.HWND, w.HWND] + [c.c_int] * 5
user.ShowWindow.argtypes = [w.HWND, c.c_int]
for method in (user.IsWindow, user.IsIconic, user.IsWindowVisible):
    method.argtypes = [w.HWND]


def wait(check, seconds=4):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = check()
        if result:
            return result
        time.sleep(0.05)
    raise RuntimeError("window timeout; fix: check the spectator worker and window")


def visible_window():
    handle = user.FindWindowW("OverslopSpectator", None)
    pid = w.DWORD()
    if handle and user.GetWindowThreadProcessId(handle, c.byref(pid)):
        if pid.value == proc.pid and user.IsWindowVisible(handle):
            return handle


exe = Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryFile(mode="w+", dir=exe.parent) as log:
    proc = subprocess.Popen(
        [exe, "--bench", "high", "--spectator"],
        env=dict(os.environ, PAIRS="540"), stdout=log, stderr=log,
    )
    try:
        window = wait(visible_window, 16)
        time.sleep(0.5)
        # SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
        assert user.SetWindowPos(window, None, 0, 0, 852, 620, 22)
        time.sleep(0.9)
        user.ShowWindow(window, 6)
        wait(lambda: user.IsIconic(window))
        time.sleep(0.55)
        user.ShowWindow(window, 9)
        wait(lambda: not user.IsIconic(window) and user.IsWindowVisible(window))
    finally:
        proc.wait(timeout=30)
    log.seek(0)
    output = log.read()
    assert proc.returncode == 0 and "Spectator stopped" not in output, output[-1000:]
    assert not user.IsWindow(window)
    sizes = [tuple(map(int, line.split()[-2:])) for line in output.splitlines() if line.startswith("D ")]
    assert sizes and sizes[0] != sizes[-1] and sizes[-1][0] <= 852, sizes[:1]
    print("Resize, minimize, restore and teardown passed", sizes[0], sizes[-1])
