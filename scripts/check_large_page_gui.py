#!/usr/bin/env python3
"""Render oversized pages with the native GPU (requires a ui-screenshot build)."""

import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zlib


def grayscale_png(width, height):
    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data)))

    # Visible black bars make the loaded page recognizable in the framebuffer.
    rows = (b"\0" + bytes([0 if y % 200 < 20 else 255]) * width for y in range(height))
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 0, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(b"".join(rows))) + chunk(b"IEND", b""))


def monitor_window(process, stop, timings):
    if sys.platform != "win32":
        return
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.WinDLL("user32", use_last_error=True)
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = [callback_type, wintypes.LPARAM]
    user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user32.IsWindowVisible.argtypes = [wintypes.HWND]
    user32.SendMessageTimeoutW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM,
                                         wintypes.LPARAM, wintypes.UINT, wintypes.UINT,
                                         ctypes.POINTER(ctypes.c_size_t)]
    user32.SendMessageTimeoutW.restype = ctypes.c_size_t
    while not stop.wait(0.025):
        windows = []

        @callback_type
        def find_window(window, _):
            owner = wintypes.DWORD()
            user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
            if owner.value == process.pid and user32.IsWindowVisible(window):
                windows.append(window)
            return True

        user32.EnumWindows(find_window, 0)
        if windows:
            started = time.perf_counter()
            result = ctypes.c_size_t()
            # WM_NULL exercises the real UI thread without changing app state.
            responded = user32.SendMessageTimeoutW(windows[0], 0, 0, 0, 2, 1000,
                                                  ctypes.byref(result))
            elapsed = time.perf_counter() - started
            if responded or process.poll() is None:
                timings.append(elapsed if responded else max(1.0, elapsed))


def check(binary, output):
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="libreomr-large-page-") as temporary:
        directory = Path(temporary)
        environment = os.environ.copy()
        for name in list(environment):
            if name.startswith("LIBREOMR_") and "SCREENSHOT" in name:
                del environment[name]
        environment.pop("EFRAME_SCREENSHOT_TO", None)
        # Isolate application preferences and error reports from the user's data.
        environment.update(APPDATA=temporary, LOCALAPPDATA=temporary, XDG_CONFIG_HOME=temporary)
        for width, height in [(196, 9819), (9819, 196), (4000, 9819), (9819, 4000)]:
            name = f"page-{width}x{height}"
            project = directory / f"{name}.json"
            project.write_text(json.dumps({
                "version": 2,
                "pages": [{"image_name": name, "image_png": list(grayscale_png(width, height)),
                           "score": {"staves": [], "notes": []}}],
            }), encoding="utf-8")
            screenshot = output / f"{name}.png"
            # A fresh path ensures a stale screenshot cannot mask a failed run.
            if screenshot.exists():
                raise FileExistsError(screenshot)
            environment["LIBREOMR_SCREENSHOT_TO"] = str(screenshot)
            with (output / f"{name}.stderr.log").open("wb") as errors:
                process = subprocess.Popen([str(binary), str(project)], env=environment,
                                           stdout=subprocess.DEVNULL, stderr=errors)
                stop = threading.Event()
                timings = []
                monitor = threading.Thread(target=monitor_window,
                                           args=(process, stop, timings), daemon=True)
                monitor.start()
                try:
                    code = process.wait(timeout=90)
                finally:
                    if process.poll() is None:
                        process.kill()
                        process.wait(timeout=10)
                    stop.set()
                    monitor.join(timeout=3)
            if code != 0:
                raise AssertionError(f"GUI returned {code}: {name}")
            image = screenshot.read_bytes()
            if image[:8] != b"\x89PNG\r\n\x1a\n" or len(image) < 1000:
                raise AssertionError(f"Missing native framebuffer: {screenshot}")
            if (directory / "libreOMR/error.log").exists():
                raise AssertionError("GUI wrote an error report")
            # The first response can include initial GPU/device setup.
            if sys.platform == "win32" and (not timings or max(timings[1:], default=0) >= 1.0):
                raise AssertionError(f"Native window stopped responding: {timings}")
            print(f"Native GUI rendered {width}x{height}: {screenshot}")
            if timings:
                print(f"  {len(timings)} window probes; longest response after startup: "
                      f"{max(timings[1:], default=0) * 1000:.1f} ms")


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
