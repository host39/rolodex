"""Uses the installed app like its owner does, on an emulator and against a stand-in service.

The desktop client writes the first contacts and reads the one the phone creates, so the two
implementations of the cipher and the photo checks meet. Needs `adb`, an emulator without a screen
lock and the client's packages (`pip install ./apps/client`). See apps/apk/README.md.
"""

import base64
import io
import os
import re
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from xml.etree import ElementTree

from PIL import Image, ImageColor, ImageDraw

ROOT = Path(__file__).parents[3]
sys.path.insert(0, str(ROOT / "apps/client/tests"))
from test_client import Service

APK = os.environ["ROLODEX_APK"]
SHOTS = Path(os.environ.get("ROLODEX_SCREENSHOTS", tempfile.gettempdir()))
APP = "com.host39.rolodex"
PORT = 3000
PIN = "2580"
KEY_FILE = "rolodex-key.bin"


def adb(*command, binary=False):
    result = subprocess.run(
        ["adb", *command], capture_output=True, check=False, timeout=120
    )
    if result.returncode:
        raise RuntimeError(
            f"adb {command}: {(result.stderr or result.stdout).decode()}"
        )
    return result.stdout if binary else result.stdout.decode()


def shell(*command):
    return adb("shell", *command)


def screen():
    """Every node on the screen, with what it says and where its middle is."""
    text = adb("exec-out", "uiautomator", "dump", "/dev/tty")
    found = re.search(r"<\?xml.*</hierarchy>", text, re.DOTALL)
    nodes = []
    for node in ElementTree.fromstring(found[0]).iter("node") if found else ():
        left, top, right, bottom = map(int, re.findall(r"\d+", node.get("bounds")))
        says = [node.get("text"), node.get("content-desc")]
        nodes.append(
            (says, node.get("class"), ((left + right) // 2, (top + bottom) // 2))
        )
    return nodes


def shot(name):
    (SHOTS / f"{name}.png").write_bytes(adb("exec-out", "screencap", "-p", binary=True))


def wait(find, what, seconds=60):
    end = time.monotonic() + seconds
    nodes = []
    while time.monotonic() < end:
        nodes = screen()
        if found := find(nodes):
            return found
        time.sleep(0.5)
    shot("failure")
    raise AssertionError(f"No {what} in {[says for says, *_ in nodes if any(says)]}")


def see(text, seconds=60):
    def find(nodes):
        return next((at for says, _, at in nodes if text in says), None)

    return wait(find, text, seconds)


def tap(text):
    x, y = see(text)
    shell("input", "tap", str(x), str(y))


def fill(index, text, erase=0):
    """Types into the page's text fields by their order."""

    def find(nodes):
        fields = [at for _, kind, at in nodes if kind == "android.widget.EditText"]
        return fields[index] if len(fields) > index else None

    x, y = wait(find, f"field {index}")
    shell("input", "tap", str(x), str(y))
    time.sleep(1)
    if erase:
        shell("input", "keyevent", "KEYCODE_MOVE_END", *["KEYCODE_DEL"] * erase)
    shell("input", "text", text)


def back():
    shell("input", "keyevent", "KEYCODE_BACK")


def hide_keyboard():
    if "mInputShown=true" in shell("dumpsys", "input_method"):
        back()
        time.sleep(1)


def enter_pin():
    """Answers Android's own prompt, which is not part of the app."""

    def find(nodes):
        kinds = [kind for _, kind, _ in nodes]
        return (
            "android.webkit.WebView" not in kinds and "android.widget.EditText" in kinds
        )

    wait(find, "PIN prompt")
    time.sleep(1)
    shell("input", "text", PIN)
    shell("input", "keyevent", "KEYCODE_ENTER")


def start():
    shell("am", "start", "-W", "-n", f"{APP}/.MainActivity")


def photo():
    """Wide with a green left half, and turned by its metadata: upright, green is on top."""
    image = Image.new("RGB", (1200, 800), "#a54e32")
    ImageDraw.Draw(image).rectangle((0, 0, 600, 800), fill="#47735c")
    metadata = Image.Exif()
    metadata[0x0112] = 6
    output = io.BytesIO()
    image.save(output, format="JPEG", exif=metadata)
    data = base64.b64encode(output.getvalue()).decode()
    return {"name": "face.jpg", "mime": "image/jpeg", "data": data}


class PhoneTests(Service):
    def setUp(self):
        super().setUp()
        SHOTS.mkdir(parents=True, exist_ok=True)
        shell("settings", "put", "global", "window_animation_scale", "0")
        # The emulator's keyboard asks for contacts when it first opens.
        keyboard = "com.android.inputmethod.latin"
        shell("pm", "grant", keyboard, "android.permission.READ_CONTACTS")
        shell("locksettings", "set-pin", PIN)
        self.addCleanup(shell, "locksettings", "clear", "--old", PIN)
        adb("reverse", f"tcp:{PORT}", f"tcp:{self.server.server_port}")
        with tempfile.NamedTemporaryFile() as key:
            key.write(self.key)
            key.flush()
            adb("push", key.name, f"/sdcard/Download/{KEY_FILE}")
        # The file picker lists what the media index knows.
        volume = ("--method", "scan_volume", "--arg", "external_primary")
        shell("content", "call", "--uri", "content://media", *volume)
        self.addCleanup(shell, "rm", f"/sdcard/Download/{KEY_FILE}")
        adb("install", "-r", APK)
        self.addCleanup(adb, "uninstall", APP)

    def test_connect_use_lock_and_disconnect(self):
        dana = self.client.create({"name": "Dana Reed", "tags": ["Work"]})
        self.client.create(
            {
                "name": "Charlie Lake",
                "work": "Teacher",
                "employer": "Example School",
                "numbers": ["+1 202 555 0101"],
                "photos": [photo()],
                "attachments": [
                    {"name": "menu.txt", "mime": "text/plain", "data": "YWJj"}
                ],
                "relationships": [{"type": "Friend", "id": dana.id}],
            }
        )

        start()
        see("Connect This Phone")
        shot("connect")
        fill(0, f"http://127.0.0.1:{PORT}", erase=len("https://"))
        fill(1, self.server.token)
        hide_keyboard()
        tap("Choose Your Key File")
        tap("Show roots")
        tap("Downloads")
        tap(KEY_FILE)
        see("Connect This Phone")
        tap("Connect")
        enter_pin()
        see("Open Charlie Lake")
        time.sleep(1)
        shot("contacts")
        with Image.open(SHOTS / "contacts.png") as image:
            page = ImageColor.getrgb("#f4f1ea")
            for y in (5, image.height - 5):
                self.assertEqual(image.convert("RGB").getpixel((5, y)), page)

        tap("Open Charlie Lake")
        see("Edit")
        time.sleep(1)
        shot("contact")
        tap("Notes and Files")
        tap("menu.txt")
        x, y = wait(
            lambda nodes: next(
                (at for says, _, at in nodes if "save" in map(str.casefold, says)), None
            ),
            "Save",
        )
        self.addCleanup(shell, "rm", "-f", "/sdcard/Download/menu.txt")
        shell("input", "tap", str(x), str(y))
        see("Edit")
        self.assertEqual(shell("cat", "/sdcard/Download/menu.txt"), "abc")
        back()
        see("New Contact")

        tap("New Contact")
        fill(0, "Robin")
        hide_keyboard()
        shot("new-contact")
        tap("Save Contact")
        see("Edit")
        self.assertIn("Robin", [item.data["name"] for item in self.client.search()])
        back()

        tap("Menu")
        shot("menu")
        tap("Lock Rolodex")
        see("Unlock Rolodex")
        shot("unlock")
        tap("Unlock With Screen Lock")
        enter_pin()
        see("Open Robin")

        # A new process has no key until the owner unlocks again.
        shell("am", "force-stop", APP)
        start()
        tap("Unlock With Screen Lock")
        enter_pin()
        see("Open Charlie Lake")

        tap("Menu")
        tap("Settings")
        tap("Privacy and Assistant")
        time.sleep(1)
        shot("privacy")
        tap("Disconnect")
        see("Disconnect This Phone?")
        x, y = wait(
            lambda nodes: [at for says, _, at in nodes if "Disconnect" in says][-1:],
            "Disconnect",
        )[0]
        shell("input", "tap", str(x), str(y))
        see("Connect This Phone")


if __name__ == "__main__":
    unittest.main()
