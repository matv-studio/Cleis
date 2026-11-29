# Shared pieces for the Cleis work canvas (dark theme, Cleis charter tokens).
ACC = "#977327"; ACC_SOFT = "rgba(151,115,39,.18)"; ACC_TEXT = "#c9ac6e"
BG = "#191919"; SURF = "#1f1f1f"; RAISED = "#262626"; HOVER = "#2e2e2e"; ACTIVE = "#383838"
LINE = "#2e2e2e"; LINE2 = "#383838"; TEXT = "#ededed"; MUTED = "#a3a3a3"; FAINT = "#969696"
BLUE = "#7fb0ff"; GREEN = "#7fd6a3"; ORANGE = "#f3aa55"; RED = "#ff9b92"; PURPLE = "#a684ff"; TEAL = "#4fc3d1"

P = {
 "key": '<circle cx="5.5" cy="10.5" r="3"/><path d="M7.6 8.4 13 3M11 5l1.5 1.5"/>',
 "users": '<circle cx="6" cy="5.5" r="2.3"/><path d="M1.8 13c.4-2.4 2.1-3.6 4.2-3.6s3.8 1.2 4.2 3.6M10.5 3.5a2.2 2.2 0 0 1 0 4.3M12.3 9.7c1.1.5 1.8 1.6 2 3.3"/>',
 "user": '<circle cx="8" cy="5.5" r="2.5"/><path d="M3 13.5c.5-2.7 2.5-4 5-4s4.5 1.3 5 4"/>',
 "calendar": '<rect x="2" y="3" width="12" height="11" rx="1.5"/><path d="M2 6.5h12M5.5 1.5v3M10.5 1.5v3"/>',
 "check": '<path d="m3 8.5 3 3 7-7"/>',
 "plus": '<path d="M8 3v10M3 8h10"/>',
 "search": '<circle cx="7" cy="7" r="4.5"/><path d="m10.5 10.5 3 3"/>',
 "chevL": '<path d="m10 4-4 4 4 4"/>', "chevR": '<path d="m6 4 4 4-4 4"/>', "chev": '<path d="m4 6 4 4 4-4"/>',
 "clock": '<circle cx="8" cy="8" r="6"/><path d="M8 4.5V8l2.5 1.5"/>',
 "link": '<path d="M7 9a3 3 0 0 0 4.2 0l2-2A3 3 0 0 0 9 2.8l-.8.8M9 7a3 3 0 0 0-4.2 0l-2 2A3 3 0 0 0 7 13.2l.8-.8"/>',
 "doc": '<path d="M3.5 1.5h6l3 3v10h-9Z"/><path d="M9.5 1.5v3h3M5.5 8h5M5.5 10.5h5"/>',
 "folder": '<path d="M1.5 4.5v7A1.5 1.5 0 0 0 3 13h10a1.5 1.5 0 0 0 1.5-1.5V6A1.5 1.5 0 0 0 13 4.5H8L6.5 3H3a1.5 1.5 0 0 0-1.5 1.5Z"/>',
 "video": '<rect x="1.5" y="4" width="9" height="8" rx="1.5"/><path d="m10.5 7 4-2.5v7l-4-2.5"/>',
 "pin": '<path d="M8 14.5s4.5-4 4.5-8a4.5 4.5 0 0 0-9 0c0 4 4.5 8 4.5 8Z"/><circle cx="8" cy="6.5" r="1.5"/>',
 "bell": '<path d="M4 11V7a4 4 0 0 1 8 0v4l1.5 1.5h-11ZM6.5 14h3"/>',
 "flag": '<path d="M3 14.5V2M3 2.5h8l-1.5 3 1.5 3H3"/>',
 "list": '<path d="M6 4h8M6 8h8M6 12h8"/><circle cx="2.8" cy="4" r=".6" fill="currentColor"/><circle cx="2.8" cy="8" r=".6" fill="currentColor"/><circle cx="2.8" cy="12" r=".6" fill="currentColor"/>',
 "board": '<rect x="2" y="2.5" width="3.5" height="11" rx="1"/><rect x="6.25" y="2.5" width="3.5" height="7" rx="1"/><rect x="10.5" y="2.5" width="3.5" height="9" rx="1"/>',
 "timeline": '<path d="M2 4h6M5 8h7M3 12h5"/>',
 "gift": '<rect x="2" y="6" width="12" height="8" rx="1"/><path d="M8 6v8M2 9h12M8 6S6.5 2.5 4.5 3.5 6 6 8 6Zm0 0s1.5-3.5 3.5-2.5S10 6 8 6Z"/>',
 "refresh": '<path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9M13.5 2.5v3h-3"/>',
 "more": '<circle cx="3.5" cy="8" r=".6" fill="currentColor"/><circle cx="8" cy="8" r=".6" fill="currentColor"/><circle cx="12.5" cy="8" r=".6" fill="currentColor"/>',
 "x": '<path d="m4 4 8 8M12 4l-8 8"/>',
 "grip": '<circle cx="6" cy="4" r=".6" fill="currentColor"/><circle cx="10" cy="4" r=".6" fill="currentColor"/><circle cx="6" cy="8" r=".6" fill="currentColor"/><circle cx="10" cy="8" r=".6" fill="currentColor"/><circle cx="6" cy="12" r=".6" fill="currentColor"/><circle cx="10" cy="12" r=".6" fill="currentColor"/>',
 "shield": '<path d="M8 1.5 13 3.5v4c0 3.2-2.1 5.6-5 7-2.9-1.4-5-3.8-5-7v-4Z"/>',
 "lock": '<rect x="3" y="7" width="10" height="7" rx="1.5"/><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2"/>',
 "mail": '<rect x="2" y="3.5" width="12" height="9" rx="1.5"/><path d="m2.5 4.5 5.5 4 5.5-4"/>',
 "phone": '<rect x="4.5" y="1.5" width="7" height="13" rx="1.5"/><path d="M7 12.5h2"/>',
 "box": '<rect x="2.5" y="2.5" width="11" height="11" rx="2"/>',
 "boxck": '<rect x="2.5" y="2.5" width="11" height="11" rx="2"/><path d="m5 8 2 2 4-4"/>',
 "spark": '<path d="M8 2v3M8 11v3M2 8h3M11 8h3"/>',
 "home": '<path d="M2.5 7.5 8 3l5.5 4.5V13a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1Z"/>',
 "table": '<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><path d="M2 6.5h12M6.5 6.5v7"/>',
 "at": '<circle cx="8" cy="8" r="2.5"/><path d="M10.5 8v1a2 2 0 0 0 4 0V8a6.5 6.5 0 1 0-2.6 5.2"/>',
}
def i(name, size=14, color="currentColor"):
    return f'<svg width="{size}" height="{size}" viewBox="0 0 16 16" fill="none" stroke="{color}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex:none">{P[name]}</svg>'

HEAD = '''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=Geist:wght@400;500;600&amp;family=Geist+Mono&amp;display=swap" rel="stylesheet">
<style>
body{margin:0;background:#141414}
a{color:#c9ac6e}a:hover{color:#e0c58a}
.ic{display:inline-flex;align-items:center;justify-content:center;width:28px;height:28px;border-radius:6px;border:0;background:transparent;color:#a3a3a3;padding:0;font:inherit;cursor:pointer}
.chip{display:inline-flex;align-items:center;gap:4px;height:20px;padding:0 7px;border-radius:999px;font-size:11px;font-weight:530;background:#2e2e2e;color:#a3a3a3;white-space:nowrap}
.av{display:inline-flex;align-items:center;justify-content:center;width:22px;height:22px;border-radius:999px;font-size:10px;font-weight:620;color:#191919;flex:none}
.btn{display:inline-flex;align-items:center;gap:6px;height:28px;padding:0 10px;border-radius:6px;border:0;font:inherit;font-weight:530;cursor:pointer;background:#2e2e2e;color:#ededed}
.lbl{font-size:11px;font-weight:530;color:#969696;text-transform:none}
.row{display:flex;align-items:center;gap:8px}
</style>
</helmet>
'''
TAIL = '''
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":1440,"height":{h}}}}}'>
class Component extends DCLogic {{
renderVals() {{ return {{}}; }}
}}
</script>
</body>
</html>
'''
TABS = ["Vault", "Contacts", "Calendar", "Projects", "Pages", "Health", "Activity", "Settings"]

def shell(title, active, body, h=900, primary="New event"):
    tabs = ""
    for t in TABS:
        if t == active:
            tabs += f'<a href="#" style="height:33px;margin-bottom:-1px;padding:0 16px;display:flex;align-items:center;color:{ACC_TEXT};background:{BG};border:1px solid {ACC};border-bottom:0;border-radius:8px 8px 0 0;font-weight:530;text-decoration:none">{t}</a>'
        else:
            tabs += f'<a href="#" style="height:32px;padding:0 16px;display:flex;align-items:center;color:{MUTED};font-weight:530;text-decoration:none">{t}</a>'
    top = f'''<header style="height:44px;flex:none;display:grid;grid-template-columns:minmax(0,1fr) auto minmax(0,1fr);align-items:end;padding:0 8px 0 12px;background:#2a2a2a;border-bottom:1px solid {ACC}">
<div class="row" style="height:44px"><span style="width:22px;height:22px;border-radius:6px;background:{ACC};display:inline-flex;align-items:center;justify-content:center;color:#000">{i("key",13,"#000")}</span><span style="font-weight:530">Example Studio</span>{i("chev",12,MUTED)}</div>
<nav style="display:flex;align-items:flex-end;height:44px" aria-label="Main">{tabs}</nav>
<div class="row" style="height:44px;justify-content:flex-end"><span class="chip" style="background:transparent;color:{MUTED}"><span style="width:6px;height:6px;border-radius:9px;background:{GREEN}"></span>Synced</span><span class="av" style="background:{ACC_TEXT}">LM</span><button class="btn" style="background:{ACC};color:#000">{i("plus",13,"#000")}{primary}</button></div>
</header>'''
    return HEAD.replace('{title}', title) + f'''<div style="width:100%;min-width:1280px;height:{h}px;box-sizing:border-box;display:flex;flex-direction:column;background:{BG};color:{TEXT};font-family:Geist,system-ui,sans-serif;font-size:13px;line-height:1.45;border:1px solid {LINE2};border-radius:10px;overflow:hidden">
{top}
<div style="flex:1;min-height:0;display:flex">{body}</div>
<footer style="height:26px;flex:none;display:flex;align-items:center;gap:12px;padding:0 12px;border-top:1px solid {LINE};font-size:11px;color:{FAINT}"><span>{title}</span><span style="flex:1"></span><span class="row" style="gap:5px">{i("shield",12)}End-to-end encryption</span><span>Saved</span></footer>
</div>''' + TAIL.format(h=h)

def side(title, items, extra=""):
    out = f'<aside style="width:220px;flex:none;border-right:1px solid {LINE};background:{SURF};padding:10px 8px;display:flex;flex-direction:column;gap:2px;overflow:hidden">'
    for it in items:
        if it[0] == "head":
            out += f'<div class="lbl" style="padding:12px 8px 4px">{it[1]}</div>'
            continue
        ic, label, n, active, dot = (list(it) + [None, None, None])[:5]
        bg = f"background:{ACC_SOFT};color:{ACC_TEXT};" if active else ""
        mark = f'<span style="width:10px;height:10px;border-radius:3px;background:{dot};flex:none"></span>' if dot else i(ic, 14)
        out += f'<div class="row" style="height:28px;padding:0 8px;border-radius:6px;{bg}">{mark}<span style="flex:1">{label}</span><span style="color:{FAINT};font-size:12px">{n if n is not None else ""}</span></div>'
    out += extra + '</aside>'
    return out
