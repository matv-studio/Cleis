"""README picture of Quick Access ("Autofill everywhere", 13/12/2026): the Quick Access window
alone, on the gradient of the phone mockups (78b), nothing of the app behind it.
Run from the repository (needs Xvfb, xdotool, ImageMagick and a debug build):
python3 design/tools/readme_quick_access.py"""
import glob
import os
import subprocess

from PIL import Image, ImageDraw, ImageFilter

W, H = 1440, 900
# The picture: 16:10 like the others, the window at its real size (crisp text).
PW, PH = 960, 600
SHOT = "/tmp/readme-quick-access.png"
for old in glob.glob("/tmp/cleis-demo-*"):
    os.remove(old)
# The demo with Quick Access open; the smaller window is Quick Access.
subprocess.run(
    ["xvfb-run", "-a", "-s", f"-screen 0 {W}x{H}x24", "bash", "-c",
     "./target/debug/cleis --demo --unlocked --quick-access --theme dark >/dev/null 2>&1 & pid=$!; "
     "sleep 12; xdotool mousemove 722 262; sleep 1; xdotool mousemove 722 264; sleep 2; "
     "for w in $(xdotool search --onlyvisible --name ''); do "
     "  g=$(xdotool getwindowgeometry $w | grep Geometry | awk '{print $2}'); "
     f"  if [ \"$g\" != \"{W}x{H}\" ]; then import -window $w {SHOT}; fi; "
     "done; kill $pid"],
    check=True,
)
qa = Image.open(SHOT).convert("RGB")

# 160°, #2b3a55 to #1d1d2b, as in the phone mockups.
a, b = (0x2B, 0x3A, 0x55), (0x1D, 0x1D, 0x2B)
small = Image.new("RGB", (PW // 8, PH // 8))
px = small.load()
for y in range(small.height):
    for x in range(small.width):
        # Distance along a 160° line (top left to bottom right, mostly downward).
        t = (0.34 * x / small.width + 0.94 * y / small.height) / 1.28
        px[x, y] = tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))
bg = small.resize((PW, PH), Image.BICUBIC)

# A soft light behind the window, its shadow, its rounded corners.
x0, y0 = (PW - qa.width) // 2, (PH - qa.height) // 2
glow = Image.new("L", (PW, PH), 0)
ImageDraw.Draw(glow).ellipse((x0 - 180, y0 - 140, x0 + qa.width + 180, y0 + qa.height + 140), fill=70)
glow = glow.filter(ImageFilter.GaussianBlur(90))
bg = Image.composite(Image.new("RGB", (PW, PH), (88, 104, 150)), bg, glow)
shadow = Image.new("L", (PW, PH), 0)
ImageDraw.Draw(shadow).rounded_rectangle((x0, y0 + 18, x0 + qa.width, y0 + qa.height + 18), 14, fill=150)
shadow = shadow.filter(ImageFilter.GaussianBlur(28))
bg = Image.composite(Image.new("RGB", (PW, PH), (6, 6, 12)), bg, shadow)
mask = Image.new("L", qa.size, 0)
ImageDraw.Draw(mask).rounded_rectangle((0, 0, qa.width - 1, qa.height - 1), 12, fill=255)
bg.paste(qa, (x0, y0), mask)

bg.quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save(
    "docs/images/quick-access.png", optimize=True
)
print("docs/images/quick-access.png")
