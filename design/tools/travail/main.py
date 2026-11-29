from gen import *
RH = 50  # px per hour
H0 = 8
def ev(day, start, end, title, color, sub="", kind="solid", icon=None):
    top = (start - H0) * RH + 2
    hgt = (end - start) * RH - 4
    if kind == "block":
        style = f"border:1px dashed {color};background:rgba(255,255,255,.03);color:{TEXT}"
    else:
        style = f"background:color-mix(in srgb,{color} 22%,#1f1f1f);border-left:0;color:{TEXT};box-shadow:inset 3px 0 0 {color}"
    ic = i(icon, 11, color) if icon else ""
    subl = f'<div style="color:{MUTED};font-size:11px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{sub}</div>' if sub and hgt > 34 else ""
    return (day, f'<div style="position:absolute;left:3px;right:4px;top:{top}px;height:{hgt}px;border-radius:5px;padding:3px 6px 3px 8px;box-sizing:border-box;overflow:hidden;font-size:11.5px;{style}"><div class="row" style="gap:4px;font-weight:530;white-space:nowrap;overflow:hidden">{ic}<span style="overflow:hidden;text-overflow:ellipsis">{title}</span></div>{subl}</div>')

days = [("Mon", 30), ("Tue", 1), ("Wed", 2), ("Thu", 3), ("Fri", 4), ("Sat", 5), ("Sun", 6)]
TODAY = 1
evs = []
for d in range(5):
    evs.append(ev(d, 9.5, 10, "Team stand-up", BLUE, icon="refresh"))
evs += [
  ev(0, 14, 15.5, "Site redesign — review", PURPLE, "4 people · Meeting room", icon="users"),
  ev(1, 11, 12, "Call Camille Martin", GREEN, "Quote follow-up", icon="phone"),
  ev(1, 15, 17, "Homepage wireframes", ACC_TEXT, "Work block · task", kind="block", icon="boxck"),
  ev(2, 10, 11.5, "Workshop — Example Print", GREEN, "At the client · 3 people", icon="pin"),
  ev(3, 12.5, 13.5, "Lunch with Hugo", ACC_TEXT, ""),
  ev(3, 16, 17, "Quarterly budget", BLUE, "Example Studio", icon="users"),
  ev(4, 11, 12.5, "Client demo — Example Print", PURPLE, "Video call · 5 people", icon="video"),
  ev(4, 14, 16, "Copy for the homepage", ACC_TEXT, "Work block · task", kind="block", icon="boxck"),
]
allday = {
  1: [(ORANGE, "key", "Notion renews · €10.00")],
  2: [(PURPLE, "flag", "Milestone · Design sign-off")],
  3: [("#e98bb5", "gift", "Camille Martin's birthday")],
  4: [(ACC_TEXT, "box", "Due · Homepage copy")],
}
hours = "".join(f'<div style="height:{RH}px;box-sizing:border-box;text-align:right;padding-right:6px;font-size:11px;color:{FAINT};transform:translateY(-7px)">{h}:00</div>' for h in range(H0, 19))
cols = ""
for n, (dn, dd) in enumerate(days):
    lines = "".join(f'<div style="height:{RH}px;box-sizing:border-box;border-top:1px solid {LINE}"></div>' for _ in range(H0, 19))
    items = "".join(e[1] for e in evs if e[0] == n)
    weekend = "background:rgba(255,255,255,.015);" if n >= 5 else ""
    now = f'<div style="position:absolute;left:0;right:0;top:{(10.6-H0)*RH}px;height:2px;background:{RED}"><span style="position:absolute;left:-4px;top:-3px;width:8px;height:8px;border-radius:9px;background:{RED}"></span></div>' if n == TODAY else ""
    cols += f'<div style="position:relative;flex:1;min-width:0;border-left:1px solid {LINE};{weekend}">{lines}{items}{now}</div>'
heads = ""
alld = ""
for n, (dn, dd) in enumerate(days):
    today = n == TODAY
    num = f'<span style="display:inline-flex;align-items:center;justify-content:center;width:24px;height:24px;border-radius:999px;{"background:"+ACC+";color:#000;" if today else ""}font-weight:600">{dd}</span>'
    heads += f'<div style="flex:1;min-width:0;display:flex;align-items:center;justify-content:center;gap:6px;height:40px;color:{TEXT if today else MUTED};border-left:1px solid {LINE}">{dn} {num}</div>'
    chips = "".join(f'<div class="row" style="gap:4px;height:20px;padding:0 6px;margin:2px 3px;border-radius:4px;font-size:11px;background:color-mix(in srgb,{c} 18%,#1f1f1f);color:{TEXT};white-space:nowrap;overflow:hidden">{i(ic,11,c)}<span style="overflow:hidden;text-overflow:ellipsis">{t}</span></div>' for c, ic, t in allday.get(n, []))
    alld += f'<div style="flex:1;min-width:0;border-left:1px solid {LINE};padding:2px 0;min-height:26px">{chips}</div>'

mini = ""
cal = [["","","","","","",1],[2,3,4,5,6,7,8],[9,10,11,12,13,14,15],[16,17,18,19,20,21,22],[23,24,25,26,27,28,29],[30,"","","","","",""]]
mini_rows = ""
for wk in [[23,24,25,26,27,28,29],[30,1,2,3,4,5,6],[7,8,9,10,11,12,13],[14,15,16,17,18,19,20]]:
    cells = ""
    for k, d in enumerate(wk):
        style = f"background:{ACC};color:#000;font-weight:600;" if (d == 1 and wk[0] == 30) else (f"background:{ACC_SOFT};" if wk[0] == 30 else "")
        col = FAINT if (wk[0] == 23) else TEXT
        cells += f'<span style="width:26px;height:24px;display:inline-flex;align-items:center;justify-content:center;border-radius:5px;color:{col};{style}">{d}</span>'
    mini_rows += f'<div style="display:flex;justify-content:space-between">{cells}</div>'
minical = f'''<div style="padding:4px 6px 10px"><div class="row" style="justify-content:space-between;padding:0 2px 6px"><span style="font-weight:530">December 2026</span><span class="row" style="gap:2px">{i("chevL",13,MUTED)}{i("chevR",13,MUTED)}</span></div>
<div style="display:flex;justify-content:space-between;color:{FAINT};font-size:11px">{"".join(f'<span style="width:26px;text-align:center">{x}</span>' for x in "MTWTFSS")}</div>{mini_rows}</div>'''
def cal_row(color, label, on=True):
    box = f'<span style="width:14px;height:14px;border-radius:4px;background:{color if on else "transparent"};border:1.5px solid {color};display:inline-flex;align-items:center;justify-content:center;flex:none">{i("check",10,"#000") if on else ""}</span>'
    return f'<div class="row" style="height:26px;padding:0 8px;border-radius:6px">{box}<span style="flex:1">{label}</span></div>'
sidebar = f'''<aside style="width:220px;flex:none;border-right:1px solid {LINE};background:{SURF};padding:10px 8px;display:flex;flex-direction:column;gap:2px">
{minical}
<div class="lbl" style="padding:8px 8px 4px">My vault</div>
{cal_row(ACC_TEXT,"My calendar")}
<div class="lbl" style="padding:10px 8px 4px">Example Studio</div>
{cal_row(BLUE,"Team")}{cal_row(GREEN,"Clients")}{cal_row(PURPLE,"Projects")}
<div class="lbl" style="padding:10px 8px 4px">From Cleis</div>
{cal_row("#e98bb5","Birthdays")}{cal_row(ORANGE,"Renewals")}{cal_row(ACC_TEXT,"Task due dates")}{cal_row(PURPLE,"Milestones",False)}
<span style="flex:1"></span>
<div class="row" style="height:28px;padding:0 8px;color:{MUTED}">{i("plus",14)}<span>New calendar</span></div>
</aside>'''

seg = "".join(f'<button style="height:24px;padding:0 10px;border:0;border-radius:5px;font:inherit;font-size:12px;cursor:pointer;{"background:"+ACC_SOFT+";color:"+ACC_TEXT if v=="Week" else "background:transparent;color:"+MUTED}">{v}</button>' for v in ["Day","Week","Month","Agenda","Team"])
toolbar = f'''<div class="row" style="height:44px;flex:none;padding:0 12px;border-bottom:1px solid {LINE};gap:10px">
<button class="btn">Today</button><button class="ic" aria-label="Previous week">{i("chevL")}</button><button class="ic" aria-label="Next week">{i("chevR")}</button>
<span style="font-size:15px;font-weight:600">Nov 30 – Dec 6, 2026</span><span style="flex:1"></span>
<div class="row" style="height:28px;padding:0 8px;border:1px solid {LINE2};border-radius:6px;width:200px;color:{FAINT}">{i("search",13)}<span>Search</span><span style="flex:1"></span><span style="font-size:11px">Ctrl+K</span></div>
<div style="display:flex;padding:2px;border-radius:7px;background:{RAISED}">{seg}</div>
</div>'''

grid = f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column">{toolbar}
<div style="display:flex;padding-left:52px;flex:none">{heads}</div>
<div style="display:flex;padding-left:0;flex:none;border-bottom:1px solid {LINE2}"><div style="width:52px;flex:none;font-size:11px;color:{FAINT};text-align:right;padding:6px 6px 0 0;box-sizing:border-box">All day</div>{alld}</div>
<div style="flex:1;min-height:0;display:flex;overflow:hidden;padding-top:8px"><div style="width:52px;flex:none">{hours}</div>{cols}</div>
</section>'''

def task(done, title, proj, pcol, who, wcol, due=""):
    box = i("boxck" if done else "box", 16, GREEN if done else MUTED)
    t = f'text-decoration:line-through;color:{FAINT}' if done else ''
    return f'''<div class="row" style="align-items:flex-start;padding:7px 4px;border-radius:6px">{box}<div style="flex:1;min-width:0"><div style="{t}">{title}</div><div class="row" style="gap:6px;margin-top:3px"><span class="chip" style="background:color-mix(in srgb,{pcol} 16%,#262626);color:{pcol}">{proj}</span>{f'<span style="font-size:11px;color:{RED}">{due}</span>' if due else ''}</div></div><span class="av" style="background:{wcol}">{who}</span></div>'''
right = f'''<aside style="width:300px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column">
<div style="padding:14px 16px 8px"><div class="lbl">Today</div><div style="font-size:15px;font-weight:600">Tuesday, December 1</div></div>
<div style="margin:4px 12px 10px;padding:10px 12px;border-radius:8px;background:color-mix(in srgb,{GREEN} 12%,#262626);border:1px solid color-mix(in srgb,{GREEN} 35%,transparent)">
<div class="row" style="justify-content:space-between"><span class="lbl" style="color:{GREEN}">Next · in 25 min</span><span style="font-size:11px;color:{MUTED}">11:00 – 12:00</span></div>
<div style="font-weight:600;margin-top:2px">Call Camille Martin</div>
<div class="row" style="gap:6px;margin-top:6px;color:{MUTED};font-size:12px">{i("user",12)}Example Print · {i("phone",12)}+33 6 99 00 12 35</div>
<div class="row" style="gap:6px;margin-top:8px"><span class="chip">{i("doc",11)}Quote v2</span><span class="chip">{i("key",11)}Example Print portal</span></div></div>
<div class="row" style="padding:6px 16px 2px;justify-content:space-between"><span class="lbl">Tasks · 4</span><span style="font-size:11px;color:{FAINT}">My tasks</span></div>
<div style="padding:0 12px">
{task(False,"Send the revised quote","Example Print",GREEN,"LM",ACC_TEXT,"Overdue · Nov 30")}
{task(False,"Homepage wireframes","Site redesign",PURPLE,"LM",ACC_TEXT)}
{task(False,"Change the weak password of Office router","Health",ORANGE,"LM",ACC_TEXT)}
{task(True,"Book the meeting room","Studio",BLUE,"HB",BLUE)}
</div>
<div class="row" style="padding:12px 16px 2px"><span class="lbl">Reminders</span></div>
<div style="padding:0 16px;display:flex;flex-direction:column;gap:6px;color:{MUTED};font-size:12px">
<div class="row">{i("key",13,ORANGE)}<span style="flex:1">Notion renews today · €10.00</span></div>
<div class="row">{i("gift",13,"#e98bb5")}<span style="flex:1">Camille Martin's birthday · Thursday</span></div>
</div>
</aside>'''
if __name__ == "__main__":
    html = shell("Calendar — week", "Calendar", sidebar + grid + right, primary="New event")
    open("project/Main.dc.html","w").write(html)
    print(len(html))
