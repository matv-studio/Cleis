from kit2 import *
from cal_more import settings_cal, boxed

def settings_nav(active):
    side = settings_cal().split('<div style="flex:1;min-width:0;overflow:hidden;padding:20px 32px">')[0]
    side = side.replace(f'background:{ACC_SOFT};color:{ACC_TEXT};">Calendar', '">Calendar')
    return side.replace(f'">{active}<', f'background:{ACC_SOFT};color:{ACC_TEXT};">{active}<', 1)

def settings_tabs():
    def row(icon, name, on, note="", locked=False, last=False):
        b = "" if last else f"border-bottom:1px solid {LINE};"
        right = (f'<span class="row" style="gap:6px;font-size:12px;color:{FAINT}">{i("lock",12)}Admins only</span>' if locked else switch(on))
        nt = f'<span style="font-size:11px;color:{FAINT}">{note}</span>' if note else ""
        return f'<div class="row" style="height:46px;padding:0 14px 0 8px;gap:10px;{b}"><span style="cursor:grab;display:inline-flex">{i("grip",14,FAINT)}</span>{i(icon,15,MUTED)}<span style="flex:1;{"" if on or locked else "color:"+MUTED}">{name}</span>{nt}{right}</div>'
    dragging = f'<div class="row" style="height:46px;padding:0 14px 0 8px;gap:10px;background:{RAISED};outline:1px solid {ACC};border-radius:8px;box-shadow:0 10px 28px rgba(0,0,0,.45);transform:translateX(10px) rotate(-.4deg);position:relative;z-index:2">{i("grip",14,MUTED)}{i("users",15,MUTED)}<span style="flex:1">Contacts</span>{switch(True)}</div>'
    rows = (row("key","Vault",True) + row("calendar","Calendar",True) + row("doc","Library",True) + dragging
            + row("shield","Health",True,"Off by default for members") + row("clock","Activity",True,"",True)
            + f'<div class="row" style="height:46px;padding:0 14px 0 8px;gap:10px">{i("grip",14,FAINT)}{i("gear",15,MUTED)}<span style="flex:1">Settings</span><span class="row" style="gap:6px;font-size:12px;color:{FAINT}">{i("lock",12)}Always shown</span></div>')
    content = f'''<div style="flex:1;min-width:0;overflow:hidden;padding:20px 32px"><div style="max-width:720px;display:flex;flex-direction:column;gap:18px">
<div style="font-size:20px;font-weight:600">Preferences</div>
<div><div class="row" style="padding:6px 0"><span style="font-weight:600;flex:1">Tabs</span><button class="btn" style="background:{RAISED};height:26px;font-size:12px">{i("refresh",12)}Default order</button></div>
<div style="border-radius:10px;background:{SURF};border:1px solid {LINE};overflow:visible;position:relative">{rows}</div>
<div style="position:absolute"></div></div>
<div><div style="font-weight:600;padding:6px 0">Side panels</div><div style="border-radius:10px;background:{SURF};border:1px solid {LINE}">
<div class="row" style="height:46px;padding:0 14px;border-bottom:1px solid {LINE}"><span style="flex:1">Remember width and open panels per tab</span>{switch(True)}</div>
<div class="row" style="height:46px;padding:0 14px"><span style="flex:1">Show or hide the sidebar</span><span class="chip">Ctrl \\</span></div></div></div>
</div></div>'''
    return settings_nav("Preferences") + content

if __name__ == "__main__":
    write("Settings-Tabs", shell2("Settings — Preferences", "Settings", settings_tabs(), primary=None))
