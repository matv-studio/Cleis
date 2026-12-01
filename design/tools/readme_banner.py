"""README banner (D-178): the logo, the name and what Cleis is, beside the Vault, on the violet
default accent. Run from the repository: python3 design/tools/readme_banner.py
(needs target/app-captures/vault-dark.png: design/tools/appshots.sh)."""
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H = 1600, 560
ACCENT = (73, 74, 106)
FONTS = "crates/cleis-app/assets/fonts/"

bg = Image.new("RGB", (W, H), (20, 20, 24))
# A soft violet light from the left.
glow = Image.new("L", (W, H), 0)
ImageDraw.Draw(glow).ellipse((-500, -400, 900, 900), fill=255)
glow = glow.filter(ImageFilter.GaussianBlur(180))
violet = Image.new("RGB", (W, H), (88, 90, 140))
bg = Image.composite(violet, bg, glow.point(lambda v: int(v * 0.55)))

d = ImageDraw.Draw(bg)
logo = Image.open("crates/cleis-app/assets/logo-light.png").convert("RGBA").resize((96, 96))
bg.paste(logo, (90, 120), logo)
title = ImageFont.truetype(FONTS + "Geist-SemiBold.ttf", 84)
sub = ImageFont.truetype(FONTS + "Geist-Regular.ttf", 30)
small = ImageFont.truetype(FONTS + "Geist-Medium.ttf", 22)
d.text((210, 118), "Cleis", font=title, fill=(245, 245, 250))
lines = ["Passwords, contacts, calendar", "and pages, end-to-end encrypted,", "on your own computers."]
for i, line in enumerate(lines):
    d.text((92, 260 + i * 42), line, font=sub, fill=(214, 214, 228))
chips = ["Windows", "macOS", "Your own server or cloud"]
x = 92
for c in chips:
    w = d.textlength(c, font=small) + 36
    d.rounded_rectangle((x, 420, x + w, 462), radius=21, fill=(44, 45, 66), outline=(98, 100, 150))
    d.text((x + 18, 428), c, font=small, fill=(230, 230, 240))
    x += w + 14

shot = Image.open("target/app-captures/vault-dark.png").convert("RGB")
shot = shot.resize((900, int(900 * shot.height / shot.width)), Image.LANCZOS)
mask = Image.new("L", shot.size, 0)
ImageDraw.Draw(mask).rounded_rectangle((0, 0, shot.width, shot.height), radius=14, fill=255)
shadow = Image.new("RGBA", (shot.width + 80, shot.height + 80), (0, 0, 0, 0))
ImageDraw.Draw(shadow).rounded_rectangle((40, 50, shot.width + 40, shot.height + 50), radius=18, fill=(0, 0, 0, 170))
shadow = shadow.filter(ImageFilter.GaussianBlur(22))
ox, oy = 640, 70
bg.paste(shadow, (ox - 40, oy - 40), shadow)
bg.paste(shot, (ox, oy), mask)
ImageDraw.Draw(bg).rounded_rectangle((ox, oy, ox + shot.width, oy + shot.height), radius=14, outline=(98, 100, 150), width=1)

bg.quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save("docs/images/banner.png", optimize=True)
print("docs/images/banner.png")
