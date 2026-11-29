from cal2 import *

# ---------- Month (weekends shown) ----------
def month():
    weeks = [[30,1,2,3,4,5,6],[7,8,9,10,11,12,13],[14,15,16,17,18,19,20],[21,22,23,24,25,26,27],[28,29,30,31,1,2,3]]
    items = {
     (0,0): [("Kick-off — Site redesign", "10:00", ACC_TEXT), ("Brand guidelines", "2h", ACC_TEXT), ("Retouch key visual", "1h", TEAL)],
     (0,1): [("Call Camille Martin", "11:00", ACC_TEXT), ("Homepage wireframes", "2h", ACC_TEXT), ("Newsletter December", "3h", TEAL)],
     (0,2): [("Monthly all-hands", "9:30", BLUE), ("Workshop — Example Print", "10:00", PURPLE), ("Copy review", "1h", ACC_TEXT)],
     (0,3): [("Navigation and footer", "3h", TEAL), ("Quarterly budget", "16:00", BLUE)],
     (0,4): [("Client demo — Example Print", "11:00", ACC_TEXT), ("Copy for the homepage", "3h", ACC_TEXT)],
     (1,0): [("Site redesign — review", "14:00", ACC_TEXT), ("Shoot — Example Hotels", "full day", TEAL)],
     (1,1): [("Edit — Example Hotels", "4h", TEAL)],
     (1,3): [("Design tokens", "4h", PURPLE)],
     (2,0): [("Shoot VT", "full day", TEAL)],
     (2,2): [("Studio Christmas lunch", "12:30", BLUE)],
     (3,4): [("Studio closed", "", BLUE)],
    }
    more = {(0,0): 2, (0,2): 1}
    fromc = {(0,1): ("key","Notion renews"), (0,2): ("flag","Design sign-off"), (0,4): ("calendar","Due · Homepage copy")}
    cols = "repeat(7,minmax(0,1fr))"
    heads = "".join(f'<div style="height:28px;display:flex;align-items:center;justify-content:center;font-size:11px;color:{FAINT};border-left:1px solid {LINE}">{d}</div>' for d in ["Mon","Tue","Wed","Thu","Fri","Sat","Sun"])
    cells = ""
    for w, wk in enumerate(weeks):
        for d, n in enumerate(wk):
            other = (w == 0 and n > 20) or (w == 4 and n < 10)
            today = (w, d) == (0, 1)
            num = f'<span style="display:inline-flex;align-items:center;justify-content:center;min-width:22px;height:20px;border-radius:999px;{"background:"+ACC+";color:#000;font-weight:600;" if today else ""}{"color:"+FAINT+";" if other else ""}font-size:12px">{"Jan 1" if (w,d)==(4,4) else n}</span>'
            inner = ""
            if (w, d) in fromc:
                ic, t = fromc[(w, d)]
                inner += chipline(t, ic)
            for t, m, c in items.get((w, d), []):
                inner += card(t, m, c, line=True)
            if (w, d) in more:
                inner += f'<div style="font-size:11px;color:{FAINT};padding-left:4px">+{more[(w,d)]} more</div>'
            wkend = "background:rgba(255,255,255,.012);" if d >= 5 else ""
            cells += f'<div style="border-left:1px solid {LINE};border-top:1px solid {LINE};padding:4px;display:flex;flex-direction:column;gap:3px;overflow:hidden;{wkend}"><div style="display:flex;justify-content:flex-end">{num}</div>{inner}</div>'
    grid = f'''<div style="display:grid;grid-template-columns:{cols};flex:none">{heads}</div>
<div style="flex:1;min-height:0;display:grid;grid-template-columns:{cols};grid-template-rows:1.5fr repeat(4,1fr);border-bottom:1px solid {LINE}">{cells}</div>'''
    return center(grid, "Month", "Grid", "December 2026", weekends=True)

# ---------- Team: one row per person shown ----------
def team():
    days = WEEK
    cols = "190px repeat(5,minmax(0,1fr))"
    heads = f'<div style="border-bottom:1px solid {LINE}"></div>' + "".join(f'<div class="row" style="justify-content:space-between;height:34px;padding:0 10px;color:{TEXT if k==TODAY else MUTED};border-left:1px solid {LINE};border-bottom:1px solid {LINE}"><span>{dn}</span><span style="{"color:"+ACC_TEXT+";font-weight:600" if k==TODAY else ""}">{dd}</span></div>' for k, (dn, dd) in enumerate(days))
    def load(h, cap=35):
        pct = int(h / cap * 100)
        col = ORANGE if pct > 90 else MUTED
        return f'<div class="row" style="gap:6px;font-size:11px;color:{FAINT}"><div style="flex:1;height:3px;border-radius:9px;background:{ACTIVE}"><div style="width:{min(pct,100)}%;height:3px;border-radius:9px;background:{col}"></div></div>{h}h</div>'
    rows = [
     ("team", None, {2: [("Monthly all-hands", "9:30", BLUE)], 3: [("Quarterly budget", "16:00 · 2 people", BLUE)]}),
     ("lea", 27, {0: [("Kick-off — Site redesign","10:00",ACC_TEXT),("Brand guidelines","2h",ACC_TEXT)], 1: [("Call Camille Martin","11:00",ACC_TEXT),("Homepage wireframes","2h",ACC_TEXT)], 2: [("Copy review","1h",ACC_TEXT)], 4: [("Client demo","11:00",ACC_TEXT),("Copy for the homepage","3h",ACC_TEXT)]}),
     ("hugo", 33, {0: [("Retouch key visual","1h",TEAL),("Kick-off — Site redesign","10:00",TEAL)], 1: [("Newsletter December","3h",TEAL)], 3: [("Navigation and footer","3h",TEAL)], 4: [("Edit — Example Hotels","4h",TEAL)]}),
     ("ines", 14, {2: [("Workshop — Example Print","10:00",PURPLE)], 1: [("Design tokens","4h",PURPLE)]}),
    ]
    body = ""
    for key, h, cells in rows:
        if key == "team":
            who = f'<div class="row" style="gap:8px;padding:8px 12px">{i("users",16,BLUE)}<div><div style="font-weight:530">Team</div><div style="font-size:11px;color:{FAINT}">Everyone · Example Studio</div></div></div>'
        else:
            who = f'<div style="padding:8px 12px;display:flex;flex-direction:column;gap:5px"><div class="row" style="gap:8px">{ph(key,26)}<div style="min-width:0"><div style="font-weight:530">{PEOPLE[key][0]}{" (me)" if key=="lea" else ""}</div></div></div>{load(h)}</div>'
        body += f'<div style="border-bottom:1px solid {LINE}">{who}</div>'
        for k in range(5):
            if key == "ines" and k >= 3:
                inner = card("Day off", "", PURPLE, line=True, faded=True)
            else:
                inner = "".join(card(t, m, c, line=True) for t, m, c in cells.get(k, []))
            bg = "background:rgba(255,255,255,.018);" if k == TODAY else ""
            body += f'<div style="border-left:1px solid {LINE};border-bottom:1px solid {LINE};padding:6px 4px;display:flex;flex-direction:column;gap:3px;{bg}">{inner}</div>'
    group = f'<div class="row" style="grid-column:1/-1;height:34px;padding:0 12px;gap:8px;color:{MUTED};border-bottom:1px solid {LINE}">{i("chevR",12)}{i("users",14)}<span style="font-weight:530">Post-prod</span>{phs(("noe","maxime","lucas"),18)}<span style="font-size:11px;color:{FAINT}">3 people · collapsed</span></div>'
    grid = f'<div style="flex:1;min-height:0;overflow:hidden;display:grid;grid-template-columns:{cols};grid-auto-rows:min-content;align-content:start">{heads}{body}{group}</div>'
    return center(grid, "Week", "Team")

# ---------- Agenda ----------
def agenda():
    def day(title, rows, today=False):
        r = ""
        for t, tm, d, bar, ppl, sub in rows:
            r += f'''<div style="display:grid;grid-template-columns:90px 14px minmax(0,1fr) 160px 90px;align-items:center;gap:10px;height:40px;padding:0 16px;border-bottom:1px solid {LINE}"><span style="color:{MUTED}">{tm}</span><span style="width:3px;height:22px;border-radius:2px;background:{bar}"></span><div style="min-width:0"><div style="font-weight:530;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{t}</div><div style="font-size:11px;color:{FAINT}">{sub}</div></div><span>{phs(ppl,20) if ppl else ""}</span><span style="color:{FAINT};font-size:12px;text-align:right">{d}</span></div>'''
        tc = ACC_TEXT if today else MUTED
        return f'<div class="row" style="height:34px;padding:0 16px;background:{SURF};border-bottom:1px solid {LINE};color:{tc};font-weight:600">{title}</div>{r}'
    body = day("Tuesday, December 1 · today", [
        ("Notion renews · €10.00", "All day", "", FROM, (), "Renewal · vault item"),
        ("Call Camille Martin", "11:00", "30 min", ACC_TEXT, ("camille",), "Example Print"),
        ("Homepage wireframes", "Anytime", "2h", ACC_TEXT, ("lea",), "Site redesign · task"),
        ("Newsletter December", "Anytime", "3h", TEAL, ("hugo",), "Hugo Bernard's calendar")], True) + day("Wednesday, December 2", [
        ("Design sign-off", "All day", "", FROM, (), "Milestone · Site redesign"),
        ("Monthly all-hands", "9:30", "1h", BLUE, (), "Team · everyone"),
        ("Workshop — Example Print", "10:00", "1h30", PURPLE, ("ines","camille"), "Inès Roux's calendar"),
        ("Copy review", "Anytime", "1h", ACC_TEXT, ("lea",), "Added by Hugo Bernard")]) + day("Thursday, December 3", [
        ("Inès — day off", "All day", "2 days", PURPLE, ("ines",), "Inès Roux's calendar"),
        ("Navigation and footer", "Anytime", "3h", TEAL, ("hugo",), "Site redesign · task"),
        ("Quarterly budget", "16:00", "1h", BLUE, ("lea","hugo"), "Team · 2 people")])
    return center(f'<div style="flex:1;min-height:0;overflow:hidden">{body}</div>', "Week", "Agenda")

if __name__ == "__main__":
    write("Cal-Month", shell2("Calendar — month", "Calendar", sidebar() + month()))
    write("Cal-Team", shell2("Calendar — team", "Calendar", sidebar() + team()))
    write("Cal-Agenda", shell2("Calendar — agenda", "Calendar", sidebar() + agenda() + right_panel()))
