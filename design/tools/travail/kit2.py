"""Second round of the mockups (29/11): calmer colours, photo avatars, thin cards."""
from gen import *

P.update({
 "eye": '<path d="M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8Z"/><circle cx="8" cy="8" r="2"/>',
 "eyeoff": '<path d="M2 2l12 12M6.6 6.6a2 2 0 0 0 2.8 2.8M4.2 4.6C2.5 5.8 1.5 8 1.5 8S4 12.5 8 12.5c1.3 0 2.5-.4 3.5-1M7 3.6c.3 0 .7-.1 1-.1 4 0 6.5 4.5 6.5 4.5s-.5.9-1.4 1.9"/>',
 "cube": '<path d="M8 1.5 14 4.8v6.4L8 14.5 2 11.2V4.8Z"/><path d="M2 4.8 8 8l6-3.2M8 8v6.5"/>',
 "play": '<path d="M5 3.5v9l7-4.5Z"/>',
 "image": '<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><circle cx="5.5" cy="6" r="1.2"/><path d="m2.5 12 3.5-3.5 2.5 2.5 2-2 3 3"/>',
 "expand": '<path d="M9.5 2.5h4v4M6.5 13.5h-4v-4M13.5 2.5 9 7M2.5 13.5 7 9"/>',
 "upload": '<path d="M8 10.5V2.5M5 5.5l3-3 3 3M2.5 10.5v2a1 1 0 0 0 1 1h9a1 1 0 0 0 1-1v-2"/>',
 "star": '<path d="m8 2 1.8 3.7 4 .6-2.9 2.8.7 4L8 11.2l-3.6 1.9.7-4-2.9-2.8 4-.6Z"/>',
 "gear": '<circle cx="8" cy="8" r="2"/><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4"/>',
 "filter": '<path d="M2 3.5h12M4.5 8h7M7 12.5h2"/>',
 "repeat": '<path d="M2.5 7V6a2 2 0 0 1 2-2h9l-2-2M13.5 9v1a2 2 0 0 1-2 2h-9l2 2"/>',
 "sub": '<path d="M3 2.5v6a2 2 0 0 0 2 2h8M10.5 8l2.5 2.5-2.5 2.5"/>',
 "comment": '<path d="M2.5 3.5h11v7.5H7L4 13.5V11H2.5Z"/>',
 "tag": '<path d="M2 2h6l6 6-6 6-6-6Z"/><circle cx="5" cy="5" r="1"/>',
 "chevD": '<path d="m4 6 4 4 4-4"/>',
 "sheet": '<rect x="2.5" y="1.5" width="11" height="13" rx="1.5"/><path d="M2.5 6h11M2.5 10h11M7 6v8.5"/>',
 "code": '<path d="m5.5 4.5-3.5 3.5 3.5 3.5M10.5 4.5 14 8l-3.5 3.5"/>',
 "callout": '<rect x="1.5" y="3" width="13" height="10" rx="2"/><path d="M4.5 6.5h7M4.5 9.5h4"/>',
 "toggle": '<path d="m5 4 4 4-4 4"/><path d="M11 12h3"/>',
 "h": '<path d="M3 3v10M9 3v10M3 8h6M11.5 6.5 13 5.5V13"/>',
 "quote": '<path d="M3 4v8M6.5 5h7M6.5 8h7M6.5 11h5"/>',
 "hash": '<path d="M5.5 2 4.5 14M11.5 2l-1 12M2.5 5.5h11M2 10.5h11"/>',
 "cloud": '<path d="M4.5 12.5h7.5a3 3 0 0 0 .3-6 4.5 4.5 0 0 0-8.6 1A2.5 2.5 0 0 0 4.5 12.5Z"/>',
 "server": '<rect x="2" y="2.5" width="12" height="4.5" rx="1"/><rect x="2" y="9" width="12" height="4.5" rx="1"/><path d="M4.5 4.75h.01M4.5 11.25h.01"/>',
 "drive": '<path d="M2 9.5 4.5 3.5h7L14 9.5v3a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1Z"/><path d="M2 9.5h12M11 11.5h.01"/>',
 "lockopen": '<rect x="3" y="7" width="10" height="7" rx="1.5"/><path d="M5.5 7V5a2.5 2.5 0 0 1 4.8-1"/>',
 "dot": '<circle cx="8" cy="8" r="2.5" fill="currentColor"/>',
 "panelL": '<rect x="1.5" y="2.5" width="13" height="11" rx="2"/><path d="M6 2.5v11"/>',
 "panelR": '<rect x="1.5" y="2.5" width="13" height="11" rx="2"/><path d="M10 2.5v11"/>',
 "grip": '<circle cx="6" cy="4" r=".9" fill="currentColor"/><circle cx="10" cy="4" r=".9" fill="currentColor"/><circle cx="6" cy="8" r=".9" fill="currentColor"/><circle cx="10" cy="8" r=".9" fill="currentColor"/><circle cx="6" cy="12" r=".9" fill="currentColor"/><circle cx="10" cy="12" r=".9" fill="currentColor"/>',
 "smile": '<circle cx="8" cy="8" r="6"/><path d="M5.5 9.5s1 1.5 2.5 1.5 2.5-1.5 2.5-1.5M6 6.3h.01M10 6.3h.01"/>',
 "info": '<circle cx="8" cy="8" r="6"/><path d="M8 7.5v3.5M8 5h.01"/>',
 "dice": '<rect x="2.5" y="2.5" width="11" height="11" rx="2"/><path d="M5.5 5.5h.01M10.5 5.5h.01M8 8h.01M5.5 10.5h.01M10.5 10.5h.01"/>',
 "copy": '<rect x="5" y="5" width="8.5" height="8.5" rx="1.5"/><path d="M11 5V3.5A1 1 0 0 0 10 2.5H3.5a1 1 0 0 0-1 1V10a1 1 0 0 0 1 1H5"/>',
 "globe": '<circle cx="8" cy="8" r="6"/><path d="M2 8h12M8 2c1.8 1.7 2.5 3.7 2.5 6S9.8 12.3 8 14C6.2 12.3 5.5 10.3 5.5 8S6.2 3.7 8 2Z"/>',
 "pen": '<path d="M10.5 2.5 13.5 5.5 5.5 13.5H2.5V10.5Z"/>',
 "sun": '<circle cx="8" cy="8" r="3"/><path d="M8 1v1.5M8 13.5V15M1 8h1.5M13.5 8H15"/>',
})

TABS2 = ["Vault", "Calendar", "Library", "Contacts", "Health", "Activity", "Settings"]

PEOPLE = {
 "lea": ("Léa Martin", "p1438761681033-6461ffad8d80"),
 "hugo": ("Hugo Bernard", "p1500648767791-00dcc994a43e"),
 "ines": ("Inès Roux", "p1531123897727-8f129e1688ce"),
 "noe": ("Noé Garnier", "p1539571696357-5a69c17a67c6"),
 "julie": ("Julie Petit", "p1580489944761-15a19d654956"),
 "maxime": ("Maxime Leroy", "p1599566150163-29194dcaad36"),
 "lucas": ("Lucas Fabre", "p1570295999919-56ceb5ecca61"),
 "camille": ("Camille Martin", "p1494790108377-be9c29b29330"),
 "antoine": ("Antoine Dubois", "p1472099645785-5658abf4ff4e"),
 "nora": ("Nora Lefèvre", "p1544005313-94ddf0286df2"),
 "paul": ("Paul Girard", "p1507003211169-0a1dd7228f2d"),
 "sarah": ("Sarah Roux", "p1534528741775-53994a69daeb"),
 "thomas": ("Thomas Morel", "p1506794778202-cad84cf45f1d"),
}
# Calendar colours: only on the left bar of a card and on small dots.
CAL = {"lea": ACC_TEXT, "hugo": TEAL, "ines": PURPLE, "noe": GREEN, "julie": "#e98bb5",
       "maxime": BLUE, "lucas": ORANGE, "team": BLUE}
FROM = "#d39a5b"  # one colour for every "From Cleis" layer (that of Task due dates)
CARD_BG = "#232323"
# Card bodies (29/11, retouched by hand on the canvas): almost the background, a hint of the hue.
BODY = {ACC_TEXT: "#1D1B19", TEAL: "#171B1B", PURPLE: "#19171D", BLUE: "#17191E", GREEN: "#171C19",
        ORANGE: "#1E1A16", "#d39a5b": "#1E1A16", "#e98bb5": "#1D1719", RED: "#1E1717", MUTED: "#1B1B1B"}
def body(c):
    return BODY.get(c, "#1C1C1C") if c else "#1C1C1C"

import json as _json, os as _os
_BLOBS = _json.load(open(_os.path.join(_os.path.dirname(__file__), "blobs.json")))
def src(f):
    return f"/_blob/{_BLOBS[f]}" if _os.environ.get("PUBLISH") else f"people/{f}.jpg"

def ph(key, size=20, ring=None):
    name, f = PEOPLE[key]
    r = f"box-shadow:0 0 0 2px {ring};" if ring else ""
    return f'<img src="{src(f)}" alt="{name}" title="{name}" style="width:{size}px;height:{size}px;border-radius:999px;object-fit:cover;flex:none;{r}">'

def phs(keys, size=18):
    out = ""
    for k, key in enumerate(keys):
        ml = "margin-left:-5px;" if k else ""
        name, f = PEOPLE[key]
        out += f'<img src="{src(f)}" alt="{name}" title="{name}" style="width:{size}px;height:{size}px;border-radius:999px;object-fit:cover;flex:none;box-shadow:0 0 0 1.5px {SURF};{ml}">'
    return f'<span class="row" style="gap:0">{out}</span>'

# Card colours are the user's choice (29/11, third feedback): none by default.
USER_COLOURS = {"Kick-off — Site redesign": ACC_TEXT, "Client demo — Example Print": ORANGE, "Client demo": ORANGE, "Inès — day off": PURPLE, "Day off": PURPLE}

def card(title, meta="", bar=None, people=(), icon=None, sel=False, faded=False, lock=False, line=False):
    """Thin card: no colour unless the user gave one; then on the left bar, a hint in the body."""
    bar = USER_COLOURS.get(title)
    if line:
        av = phs(people, 14) if people else ""
        return f'''<div style="position:relative;height:24px;box-sizing:border-box;padding:0 6px 0 {11 if bar else 8}px;border-radius:5px;background:{body(bar)};border:1px solid {LINE};display:flex;align-items:center;gap:6px;overflow:hidden;font-size:12px">{f'<span style="position:absolute;left:0;top:0;bottom:0;width:3px;background:{bar}"></span>' if bar else ""}<span style="flex:1;min-width:0;font-weight:530;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{title}</span><span style="font-size:11px;color:{MUTED}">{meta}</span>{av}</div>'''
    ic = i(icon, 12, MUTED) + " " if icon else ""
    lk = i("lock", 11, FAINT) if lock else ""
    av = phs(people, 16) if people else ""
    ring = f"box-shadow:0 0 0 1.5px {ACC_TEXT};" if sel else ""
    op = "opacity:.55;" if faded else ""
    m = f'<div class="row" style="gap:6px;font-size:11px;color:{MUTED};margin-top:1px"><span style="flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">{meta}</span>{lk}{av}</div>' if (meta or av) else ""
    return f'''<div style="position:relative;padding:5px 8px 5px {11 if bar else 8}px;border-radius:6px;background:{body(bar)};border:1px solid {LINE};overflow:hidden;{ring}{op}">{f'<span style="position:absolute;left:0;top:0;bottom:0;width:3px;background:{bar}"></span>' if bar else ""}<div class="row" style="gap:4px;font-size:12px;font-weight:530;white-space:nowrap;overflow:hidden">{ic}<span style="overflow:hidden;text-overflow:ellipsis">{title}</span></div>{m}</div>'''

def chipline(text, icon, color=FROM):
    return f'<div class="row" style="gap:5px;height:20px;padding:0 6px;border-radius:4px;font-size:11px;color:{MUTED};background:color-mix(in srgb,{color} 7%,transparent);white-space:nowrap;overflow:hidden">{i(icon,11,color)}<span style="overflow:hidden;text-overflow:ellipsis">{text}</span></div>'

def seg(items, active, size=12):
    out = ""
    for it in items:
        on = it == active
        st = f"background:{ACTIVE};color:{TEXT}" if on else f"background:transparent;color:{MUTED}"
        out += f'<span style="height:24px;padding:0 10px;display:inline-flex;align-items:center;border-radius:5px;font-size:{size}px;font-weight:530;white-space:nowrap;{st}">{it}</span>'
    return f'<div style="display:inline-flex;padding:2px;border-radius:7px;background:{RAISED};border:1px solid {LINE}">{out}</div>'

def switch(on, label=""):
    knob = f'<span style="width:28px;height:16px;border-radius:9px;background:{ACC if on else ACTIVE};position:relative;flex:none"><span style="position:absolute;top:2px;{"right:2px" if on else "left:2px"};width:12px;height:12px;border-radius:9px;background:{"#000" if on else MUTED}"></span></span>'
    return f'<span class="row" style="gap:7px;font-size:12px;color:{MUTED}">{knob}{label}</span>' if label else knob

def check(on, color=ACC_TEXT):
    return f'<span style="width:14px;height:14px;border-radius:4px;background:{color if on else "transparent"};border:1.5px solid {color if on else LINE2};display:inline-flex;align-items:center;justify-content:center;flex:none">{i("check",10,"#000") if on else ""}</span>'

def shell2(title, active, body, primary="New event", h=900, footer=None, bell=2, bell_open=False, new_open=False):
    tabs = ""
    for t in TABS2:
        if t == active:
            tabs += f'<a href="#" style="height:33px;margin-bottom:-1px;padding:0 16px;display:flex;align-items:center;color:{ACC_TEXT};background:{BG};border:1px solid {ACC};border-bottom:0;border-radius:8px 8px 0 0;font-weight:530;text-decoration:none">{t}</a>'
        else:
            tabs += f'<a href="#" style="height:32px;padding:0 16px;display:flex;align-items:center;color:{MUTED};font-weight:530;text-decoration:none">{t}</a>'
    # 29/11 (third feedback): one split button everywhere, "+ New | v"; the arrow lists what can be made.
    prim = (f'<span class="row" style="gap:0;height:28px;border-radius:6px;background:{ACC};color:#000;font-weight:600;overflow:hidden">'
            f'<button class="btn" style="background:transparent;color:#000;height:28px;padding:0 8px 0 10px">{i("plus",13,"#000")}New</button>'
            f'<span style="width:1px;height:16px;background:rgba(0,0,0,.35)"></span>'
            f'<button class="btn" aria-label="Choose what to create" style="background:{"rgba(0,0,0,.18)" if new_open else "transparent"};color:#000;height:28px;padding:0 7px">{i("chevD",13,"#000")}</button></span>') if primary else ""
    top = f'''<header style="height:44px;flex:none;display:grid;grid-template-columns:minmax(0,1fr) auto minmax(0,1fr);align-items:end;padding:0 8px 0 12px;background:#2a2a2a;border-bottom:1px solid {ACC}">
<div class="row" style="height:44px"><span style="width:22px;height:22px;border-radius:6px;background:{ACC};display:inline-flex;align-items:center;justify-content:center;color:#000">{i("key",13,"#000")}</span><span style="font-weight:530">Example Studio</span>{i("chev",12,MUTED)}</div>
<nav style="display:flex;align-items:flex-end;height:44px" aria-label="Main">{tabs}</nav>
<div class="row" style="height:44px;justify-content:flex-end;gap:10px"><span class="row" style="gap:5px;font-size:12px;color:{MUTED}"><span style="width:6px;height:6px;border-radius:9px;background:{GREEN}"></span>Synced</span>{bellbtn(bell, bell_open)}{ph("lea",24)}{prim}</div>
</header>'''
    foot = footer if footer is not None else title
    return HEAD.replace('{title}', title) + f'''<div style="width:100%;min-width:1280px;height:{h}px;box-sizing:border-box;display:flex;flex-direction:column;background:{BG};color:{TEXT};font-family:Geist,system-ui,sans-serif;font-size:13px;line-height:1.45;overflow:hidden">
{top}
<div style="flex:1;min-height:0;display:flex;position:relative">{body}</div>
<footer style="height:26px;flex:none;display:flex;align-items:center;gap:12px;padding:0 12px;border-top:1px solid {LINE};font-size:11px;color:{FAINT}"><span>{foot}</span><span style="flex:1"></span><span class="row" style="gap:5px">{i("shield",12)}End-to-end encrypted</span></footer>
</div>''' + TAIL.format(h=h)

def bellbtn(n, on=False):
    badge = f'<span style="position:absolute;top:2px;right:2px;min-width:14px;height:14px;padding:0 3px;box-sizing:border-box;border-radius:9px;background:{ACC};color:#000;font-size:9.5px;font-weight:700;display:flex;align-items:center;justify-content:center">{n}</span>' if n else ""
    bg = f"background:{ACTIVE};" if on else ""
    return f'<button class="ic" aria-label="Notifications" style="position:relative;width:30px;height:30px;{bg}">{i("bell",15,TEXT if on else MUTED)}{badge}</button>'

def panel_btn(side="L", label="Close the panel"):
    return f'<button class="ic" aria-label="{label}" title="{label}" style="width:24px;height:24px">{i("panel"+side,14,FAINT)}</button>'

def edge(side="right", active=False):
    """Resize edge of a side panel: shown on hover, a 2 px line in the accent while dragged."""
    pos = "right:-2px" if side == "right" else "left:-2px"
    col = ACC_TEXT if active else "transparent"
    return f'<span aria-hidden="true" style="position:absolute;top:0;bottom:0;{pos};width:4px;cursor:col-resize;z-index:3;background:linear-gradient(90deg,transparent 1px,{col} 1px,{col} 3px,transparent 3px)"></span>'

def lbl(t, extra=""):
    return f'<div class="row" style="padding:12px 8px 4px"><span class="lbl" style="flex:1">{t}</span>{extra}</div>'

def popover(inner, left, top, w=360, extra=""):
    return f'<div style="position:absolute;left:{left}px;top:{top}px;width:{w}px;border-radius:10px;background:{SURF};border:1px solid {LINE2};box-shadow:0 18px 48px rgba(0,0,0,.55);z-index:5;{extra}">{inner}</div>'

def scrim():
    return '<div style="position:absolute;inset:0;background:rgba(0,0,0,.45);z-index:4"></div>'

def write(name, html):
    open(f"project/{name}.dc.html", "w").write(html)
