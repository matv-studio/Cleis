import sys, asyncio
from playwright.sync_api import sync_playwright
with sync_playwright() as p:
    b = p.chromium.launch()
    pg = b.new_page(viewport={"width":1440,"height":int(sys.argv[1]) if sys.argv[1].isdigit() else 900})
    for n in [a for a in sys.argv[1:] if not a.isdigit()]:
        pg.goto(f"file:///home/claude/cleisdesign/project/{n}.dc.html")
        pg.wait_for_timeout(800)
        pg.screenshot(full_page=True, path=f"/home/claude/cleisdesign/shots_{n}.png")
    b.close()
