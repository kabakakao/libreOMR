#!/usr/bin/env python3
"""Verify Windows shell waiting, console policy, and native error reporting."""

import ctypes
from ctypes import wintypes
import os
import json
from pathlib import Path
import subprocess
import struct
import sys
import tempfile
import time
import xml.etree.ElementTree as ET


def check_console_subsystem(binary):
    # Both PE32 and PE32+ place Subsystem at offset 68 in the optional header.
    # Shells decide whether to wait from this header, before main() can run.
    with binary.open("rb") as executable:
        dos_header = executable.read(64)
        if len(dos_header) != 64 or dos_header[:2] != b"MZ":
            raise ValueError("Not a Windows executable")
        executable.seek(struct.unpack_from("<I", dos_header, 60)[0])
        pe_header = executable.read(24)
        if len(pe_header) != 24 or pe_header[:4] != b"PE\0\0":
            raise ValueError("Missing PE header")
        optional_header = executable.read(struct.unpack_from("<H", pe_header, 20)[0])
        if len(optional_header) < 70 or struct.unpack_from("<H", optional_header)[0] not in (0x10B, 0x20B):
            raise ValueError("Missing PE32/PE32+ optional header")
        subsystem = struct.unpack_from("<H", optional_header, 68)[0]
        if subsystem != 3:  # IMAGE_SUBSYSTEM_WINDOWS_CUI
            raise AssertionError(f"Expected Windows console subsystem (3), got {subsystem}; shells may not wait")

    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.LoadLibraryExW.argtypes = [wintypes.LPCWSTR, wintypes.HANDLE, wintypes.DWORD]
    kernel32.LoadLibraryExW.restype = wintypes.HMODULE
    kernel32.FindResourceW.argtypes = [wintypes.HMODULE, ctypes.c_void_p, ctypes.c_void_p]
    kernel32.FindResourceW.restype = ctypes.c_void_p
    kernel32.LoadResource.argtypes = [wintypes.HMODULE, ctypes.c_void_p]
    kernel32.LoadResource.restype = wintypes.HANDLE
    kernel32.LockResource.argtypes = [wintypes.HANDLE]
    kernel32.LockResource.restype = ctypes.c_void_p
    kernel32.SizeofResource.argtypes = [wintypes.HMODULE, ctypes.c_void_p]
    kernel32.SizeofResource.restype = wintypes.DWORD
    kernel32.FreeLibrary.argtypes = [wintypes.HMODULE]
    kernel32.FreeLibrary.restype = wintypes.BOOL
    module = kernel32.LoadLibraryExW(str(binary), None, 0x02 | 0x20)
    if not module:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        resource = kernel32.FindResourceW(module, 1, 24)  # RT_MANIFEST
        if not resource:
            raise AssertionError("Missing embedded application manifest")
        handle = kernel32.LoadResource(module, resource)
        address = kernel32.LockResource(handle)
        length = kernel32.SizeofResource(module, resource)
        if not address or not length:
            raise ctypes.WinError(ctypes.get_last_error())
        manifest = ET.fromstring(ctypes.string_at(address, length))
        policy = manifest.find(".//{http://schemas.microsoft.com/SMI/2024/WindowsSettings}consoleAllocationPolicy")
        if policy is None or policy.text.strip() != "detached":
            raise AssertionError("Missing detached console allocation policy")
    finally:
        kernel32.FreeLibrary(module)
    print("Windows shell waiting and embedded detached console policy verified")


def probe_detached_console(binary):
    # This helper is launched with DETACHED_PROCESS, so the app has no parent
    # console to inherit. Do not pass console-related creation flags to the app:
    # its own embedded manifest must prevent automatic console allocation.
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.AttachConsole.argtypes = [wintypes.DWORD]
    kernel32.AttachConsole.restype = wintypes.BOOL
    kernel32.FreeConsole.restype = wintypes.BOOL
    source = Path(__file__).resolve().parents[1] / "examples/public-domain/bach-bwv1013.pdf"
    with tempfile.TemporaryDirectory(prefix="libreomr-console-") as temporary:
        process = subprocess.Popen(
            [str(binary), str(source), "--cli", "--out", str(Path(temporary) / "score.musicxml")],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        )
        try:
            # Wait until main() is running, while recognition is still active.
            if not process.stdout.readline() or process.poll() is not None:
                raise AssertionError("Application exited before console allocation could be checked")
            if kernel32.AttachConsole(process.pid):
                kernel32.FreeConsole()
                raise AssertionError("Manifest did not prevent automatic console allocation")
            error = ctypes.get_last_error()
            if error != 6:  # ERROR_INVALID_HANDLE: target has no console.
                raise ctypes.WinError(error)
        finally:
            if process.poll() is None:
                process.kill()
            process.wait(timeout=10)
            process.stdout.close()
    print("Windows 11 desktop launch: no console allocated by the operating system")


def check_detached_console(binary):
    if sys.getwindowsversion().build < 26100:
        print("Detached manifest policy requires Windows 11 24H2+; legacy fallback applies")
        return
    result = subprocess.run(
        [sys.executable, str(Path(__file__).resolve()), "--probe-detached", str(binary)],
        creationflags=subprocess.DETACHED_PROCESS,
        capture_output=True, text=True, timeout=30,
    )
    if result.returncode:
        raise AssertionError(f"Detached console probe failed:\n{result.stdout}\n{result.stderr}")
    print(result.stdout.strip())


def check(binary, language="english"):
    user32 = ctypes.WinDLL("user32", use_last_error=True)
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = [callback_type, wintypes.LPARAM]
    user32.EnumWindows.restype = wintypes.BOOL
    user32.EnumChildWindows.argtypes = [wintypes.HWND, callback_type, wintypes.LPARAM]
    user32.EnumChildWindows.restype = wintypes.BOOL
    user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user32.GetWindowThreadProcessId.restype = wintypes.DWORD
    user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    user32.GetWindowTextW.restype = ctypes.c_int
    user32.IsWindowVisible.argtypes = [wintypes.HWND]
    user32.IsWindowVisible.restype = wintypes.BOOL
    user32.GetDlgItem.argtypes = [wintypes.HWND, ctypes.c_int]
    user32.GetDlgItem.restype = wintypes.HWND
    user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
    user32.PostMessageW.restype = wintypes.BOOL

    def window_text(window):
        text = ctypes.create_unicode_buffer(32768)
        user32.GetWindowTextW(window, text, len(text))
        return text.value

    with tempfile.TemporaryDirectory(prefix="libreomr-startup-") as temporary:
        environment = os.environ.copy()
        environment["LOCALAPPDATA"] = temporary
        environment["APPDATA"] = temporary
        settings = Path(temporary) / "libreOMR/settings.json"
        settings.parent.mkdir()
        settings.write_text(json.dumps({"language": language}), encoding="utf-8")
        title = "libreOMR - Error" if language == "english" else "libreOMR - Fehler"
        expected_labels = (("Technical details:", "Error report:") if language == "english"
                           else ("Technische Details:", "Fehlerbericht:"))
        # An empty backend set deterministically fails before app creation on
        # every Windows runner, regardless of its GPU/driver capabilities.
        environment["WGPU_BACKEND"] = ""
        stderr_path = Path(temporary) / "stderr.txt"
        with stderr_path.open("wb") as stderr:
            process = subprocess.Popen(
                [str(binary)], env=environment,
                stdout=subprocess.DEVNULL, stderr=stderr,
            )
            try:
                dialogs = []

                @callback_type
                def find_dialog(window, _):
                    owner = wintypes.DWORD()
                    user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
                    if (owner.value == process.pid and user32.IsWindowVisible(window)
                            and window_text(window) == title):
                        dialogs.append(window)
                    return True

                deadline = time.monotonic() + 45
                while time.monotonic() < deadline and process.poll() is None:
                    user32.EnumWindows(find_dialog, 0)
                    if dialogs:
                        break
                    time.sleep(0.1)
                if not dialogs:
                    raise AssertionError("No visible native error dialog after renderer failure")

                text = []
                ok_buttons = []

                @callback_type
                def collect_text(window, _):
                    label = window_text(window)
                    text.append(label)
                    if label.replace("&", "").strip() == "OK":
                        ok_buttons.append(window)
                    return True

                user32.EnumChildWindows(dialogs[0], collect_text, 0)
                description = "\n".join(text)
                for expected in (*expected_labels, "error.log", "Direct3D 12"):
                    if expected not in description:
                        raise AssertionError(f"Error dialog is missing {expected!r}: {description}")
                # Click the actual OK control. A synthetic WM_COMMAND without
                # its control HWND is ignored by the system's MessageBox.
                button = user32.GetDlgItem(dialogs[0], 1)  # IDOK
                if not button and ok_buttons:
                    button = ok_buttons[0]
                if not button:
                    raise AssertionError(f"The native error dialog has no OK button: {description}")
                if not user32.PostMessageW(button, 0x00F5, 0, 0):  # BM_CLICK
                    raise ctypes.WinError(ctypes.get_last_error())
                if process.wait(timeout=10) == 0:
                    raise AssertionError("Renderer failure returned a successful exit code")
                report = (Path(temporary) / "libreOMR/error.log").read_text(encoding="utf-8")
                if "libreOMR" not in report or "windows" not in report or "wgpu" not in report:
                    raise AssertionError(f"Incomplete error report: {report}")
            except BaseException:
                if process.poll() is None:
                    process.kill()
                process.wait(timeout=10)
                print(stderr_path.read_text(encoding="utf-8", errors="replace"), file=sys.stderr)
                raise
    print("Windows renderer failure: visible dialog, diagnostic log and failure exit code verified")


if __name__ == "__main__":
    if sys.platform != "win32":
        raise SystemExit("This smoke test requires Windows")
    if sys.argv[1] == "--probe-detached":
        probe_detached_console(Path(sys.argv[2]).resolve(strict=True))
    else:
        binary = Path(sys.argv[1]).resolve(strict=True)
        check_console_subsystem(binary)
        check_detached_console(binary)
        for language in ("english", "german"):
            check(binary, language)
