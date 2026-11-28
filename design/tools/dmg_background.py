#!/usr/bin/env python3
"""The Mac disk image's background (mockup 51d, validated 28/11/2026), drawn from the mockups
at 1x and 2x into packaging/macos/ (Playwright Chromium). Run again when the mockup changes;
release.yml only copies the two pictures.

Usage: python3 design/tools/dmg_background.py
"""
import pathlib
import socket
import subprocess
import sys
import time

from playwright.sync_api import sync_playwright

root = pathlib.Path(__file__).resolve().parents[1]
out = root.parent / "packaging/macos"
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
srv = subprocess.Popen(
    [sys.executable, "-m", "http.server", str(port), "--bind", "127.0.0.1"],
    cwd=str(root / "maquettes"),
    stdout=subprocess.DEVNULL,
    stderr=subprocess.DEVNULL,
)
time.sleep(0.8)
errs = []
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        for scale, name in [(1, "dmg-background.png"), (2, "dmg-background@2x.png")]:
            pg = b.new_page(viewport={"width": 700, "height": 540}, device_scale_factor=scale)
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(f"http://127.0.0.1:{port}/index.html?s=51d-dmg-fond&theme=light")
            pg.wait_for_selector('body[data-ready="1"]')
            pg.evaluate("document.fonts.ready")
            pg.locator("#dmg-bg").screenshot(path=str(out / name))
            pg.close()
        b.close()
finally:
    srv.terminate()
print("errors:", errs[:5])
sys.exit(1 if errs else 0)
