from kit2 import *
from main import minical

def person_row(key, on=True, sub=None):
    name = PEOPLE[key][0]
    s = f'<span style="font-size:11px;color:{FAINT}">{sub}</span>' if sub else ""
    return f'<div class="row" style="height:30px;padding:0 8px;border-radius:6px;gap:8px">{check(on, "#d4d4d4")}{ph(key,20)}<span style="flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;{"" if on else "color:"+MUTED}">{name}</span>{s}</div>'

def cal_row(color, label, on=True, extra=""):
    return f'<div class="row" style="height:30px;padding:0 8px;border-radius:6px;gap:8px">{check(on, color)}<span style="flex:1">{label}</span>{extra}</div>'

def from_row(icon, label, on=True):
    return f'<div class="row" style="height:28px;padding:0 8px;border-radius:6px;gap:8px">{check(on, FROM)}{i(icon,13,MUTED)}<span style="flex:1;{"" if on else "color:"+MUTED}">{label}</span></div>'

def sidebar(people_extra=""):
    return f'''<aside style="width:236px;flex:none;border-right:1px solid {LINE};background:{SURF};padding:10px 8px;display:flex;flex-direction:column;gap:1px;overflow:hidden;position:relative">{edge("right")}
{minical}
{lbl("Calendars")}
{cal_row(ACC_TEXT,"My calendar")}
{cal_row(BLUE,"Team",extra=f'<span style="font-size:11px;color:{FAINT}">Example Studio</span>')}
{lbl("People", f'<button class="ic" style="width:22px;height:22px" aria-label="Show a colleague">{i("plus",13)}</button>')}
{person_row("hugo")}{person_row("ines")}{person_row("noe", False)}
<div class="row" style="height:30px;padding:0 8px;border-radius:6px;gap:8px;color:{MUTED}">{i("users",14)}<span style="flex:1">Post-prod</span><span style="font-size:11px;color:{FAINT}">group · 3</span></div>
{people_extra}
<span style="flex:1"></span>
<div style="border-top:1px solid {LINE};margin:0 -8px;padding:4px 8px 0">
{lbl("From Cleis", f'<button class="ic" style="width:22px;height:22px" aria-label="Colours">{i("gear",13)}</button>')}
{from_row("calendar","Task due dates")}{from_row("flag","Milestones")}{from_row("key","Renewals")}{from_row("gift","Birthdays", False)}
</div></aside>'''

def toolbar(rng="Week", layout="Grid", title="Nov 30 – Dec 4, 2026", weekends=False, right=True):
    rp = panel_btn("R", "Show or hide the right panel") if right else ""
    return f'''<div class="row" style="height:48px;flex:none;padding:0 10px;border-bottom:1px solid {LINE};gap:8px">
{panel_btn("L", "Show or hide the sidebar")}<button class="btn" style="background:{RAISED}">Today</button><button class="ic" aria-label="Previous">{i("chevL")}</button><button class="ic" aria-label="Next">{i("chevR")}</button>
<span style="font-size:15px;font-weight:600;margin-left:4px;white-space:nowrap">{title}</span><span style="flex:1"></span>
<button class="ic" aria-label="Filter">{i("filter")}</button>
<span title="Show weekends" style="margin:0 6px">{switch(weekends,"Weekends")}</span>
{seg(["Day","Week","Month"], rng)}
{seg(["Grid","Team","My Tasks"], layout)}{rp}
</div>'''

def task_line(title, meta, bar, done=False):
    t = f"text-decoration:line-through;color:{FAINT}" if done else ""
    return f'''<div class="row" style="align-items:flex-start;padding:7px 6px;border-radius:6px;gap:9px">{i("boxck" if done else "box",15,FAINT if done else MUTED)}<div style="flex:1;min-width:0"><div style="{t}">{title}</div><div style="font-size:11px;color:{FAINT};margin-top:1px" class="row"><span style="width:6px;height:6px;border-radius:9px;background:{bar}"></span>{meta}</div></div></div>'''

def right_panel():
    return f'''<aside style="width:284px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column;position:relative">{edge("left")}
<div style="padding:14px 16px 6px"><div class="lbl">Today</div><div style="font-size:15px;font-weight:600">Tuesday, December 1</div></div>
<div style="margin:6px 12px 10px;padding:10px 12px;border-radius:8px;background:{RAISED};border:1px solid {LINE}">
<div class="row"><span class="lbl" style="flex:1">Next · in 25 min</span><span style="font-size:11px;color:{FAINT}">11:00 – 11:30</span></div>
<div style="font-weight:600;margin-top:3px">Call Camille Martin</div>
<div class="row" style="gap:6px;margin-top:6px;color:{MUTED};font-size:12px">{ph("camille",18)}Example Print<span style="flex:1"></span><button class="btn" style="height:24px;background:{ACTIVE}">{i("phone",12)}Call</button></div></div>
<div class="row" style="padding:6px 16px 2px"><span class="lbl" style="flex:1">My tasks · 4</span><span style="font-size:11px;color:{FAINT}">this week</span></div>
<div style="padding:0 10px">
{task_line("Send the revised quote", f'<span style="color:{RED}">Overdue · Nov 30</span> · Example Print', ACC_TEXT)}
{task_line("Homepage wireframes", "Today · 2h · Site redesign", ACC_TEXT)}
{task_line("Copy review", "Wed · 1h · from Hugo", ACC_TEXT)}
{task_line("Book the meeting room", "Done", ACC_TEXT, True)}
</div>
<span style="flex:1"></span>
<div style="border-top:1px solid {LINE};padding:8px 16px 12px">
<div class="row" style="padding:4px 0 6px"><span class="lbl" style="flex:1">Reminders</span>{i("bell",13,FAINT)}</div>
<div style="display:flex;flex-direction:column;gap:7px;color:{MUTED};font-size:12px">
<div class="row">{i("key",13,FROM)}<span style="flex:1">Notion renews today · €10.00</span></div>
<div class="row">{i("calendar",13,FROM)}<span style="flex:1">Homepage copy due Friday</span></div>
</div></div></aside>'''

# ---- week content (Mon Nov 30 – Fri Dec 4) ----
WEEK = [("Mon", 30), ("Tue", 1), ("Wed", 2), ("Thu", 3), ("Fri", 4)]
TODAY = 1
FROMC = {1: [("key", "Notion renews · €10.00")], 2: [("flag", "Design sign-off")], 4: [("calendar", "Due · Homepage copy")]}
CARDS = {
 0: [card("Kick-off — Site redesign", "10:00 · 1h", ACC_TEXT, ("lea","hugo","camille"), "users"),
     card("Brand guidelines", "2h · Example Print", ACC_TEXT, ("lea",)),
     card("Retouch key visual", "1h", TEAL, ("hugo",))],
 1: [card("Call Camille Martin", "11:00 · 30 min", ACC_TEXT, ("camille",), "phone"),
     card("Homepage wireframes", "2h · Site redesign", ACC_TEXT, ("lea",)),
     card("Newsletter December", "3h", TEAL, ("hugo",))],
 2: [card("Monthly all-hands", "9:30 · 1h · Team", BLUE, (), "users"),
     card("Workshop — Example Print", "10:00 · 1h30", PURPLE, ("ines","camille")),
     card("Copy review", "1h · from Hugo", ACC_TEXT, ("lea",))],
 3: [card("Navigation and footer", "3h", TEAL, ("hugo",)),
     card("Quarterly budget", "16:00 · 1h", BLUE, ("lea","hugo"), lock=True)],
 4: [card("Client demo — Example Print", "11:00 · 1h30", ACC_TEXT, ("lea","ines","camille"), "video"),
     card("Copy for the homepage", "3h · Site redesign", ACC_TEXT, ("lea",))],
}
SPANS = [(3, 4, "Inès — day off", PURPLE)]  # (from day, to day)

def week_grid(cards=CARDS, fromc=FROMC, spans=SPANS, weekends=False, sel=None):
    n = 7 if weekends else 5
    days = WEEK + ([("Sat", 5), ("Sun", 6)] if weekends else [])
    cols = f"repeat({n},minmax(0,1fr))" + ("" if weekends else " 30px")
    heads = ""
    for k, (dn, dd) in enumerate(days):
        today = k == TODAY
        num = f'<span style="display:inline-flex;align-items:center;justify-content:center;min-width:22px;height:22px;padding:0 3px;border-radius:999px;{"background:"+ACC+";color:#000;" if today else ""}font-weight:600">{dd}</span>'
        heads += f'<div class="row" style="justify-content:space-between;height:34px;padding:0 10px;color:{TEXT if today else MUTED};border-left:1px solid {LINE}"><span>{dn}</span>{num}</div>'
    if not weekends:
        heads += f'<div title="Show the weekend" style="border-left:1px solid {LINE};display:flex;align-items:center;justify-content:center;color:{FAINT};font-size:10px;writing-mode:vertical-rl">5–6</div>'
    spanrow = ""
    for a, b, t, c in spans:
        spanrow += f'<div style="grid-row:2;grid-column:{a+1}/{b+2};margin:0 4px 2px;position:relative;z-index:1">{card(t,"",c,("ines",),line=True)}</div>'
    body = ""
    for k in range(n):
        f = "".join(chipline(t, ic) for ic, t in fromc.get(k, []))
        cs = "".join(cards.get(k, []))
        bg = "background:rgba(255,255,255,.018);" if k == TODAY else ""
        body += f'<div style="grid-row:1/4;grid-column:{k+1};border-left:1px solid {LINE};{bg}"></div>'
        body += f'<div style="grid-row:1;grid-column:{k+1};padding:6px 4px 2px;display:flex;flex-direction:column;gap:3px;min-height:20px">{f}</div>'
        body += f'<div style="grid-row:3;grid-column:{k+1};padding:4px 4px;display:flex;flex-direction:column;gap:4px">{cs}</div>'
    if not weekends:
        body += f'<div style="grid-row:1/4;grid-column:6;border-left:1px solid {LINE};background:rgba(255,255,255,.012)"></div>'
    return f'''<div style="display:grid;grid-template-columns:{cols};border-bottom:1px solid {LINE};flex:none">{heads}</div>
<div style="flex:1;min-height:0;display:grid;grid-template-columns:{cols};grid-template-rows:auto auto 1fr;align-content:start;overflow:hidden">{body}{spanrow}</div>'''

def center(inner, rng="Week", layout="Grid", title="Nov 30 – Dec 4, 2026", weekends=False, right=True):
    return f'<section style="flex:1;min-width:0;display:flex;flex-direction:column;position:relative">{toolbar(rng, layout, title, weekends, right)}{inner}</section>'

if __name__ == "__main__":
    write("Cal-Week", shell2("Calendar — week", "Calendar", sidebar() + center(week_grid()) + right_panel()))
