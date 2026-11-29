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

# ---------- Team: teams one under the other, people in detail or summed up ----------
def team():
    days = WEEK
    cols = "210px repeat(5,minmax(0,1fr))"
    heads = f'<div style="border-bottom:1px solid {LINE}"></div>' + "".join(f'<div class="row" style="justify-content:space-between;height:34px;padding:0 10px;color:{TEXT if k==TODAY else MUTED};border-left:1px solid {LINE};border-bottom:1px solid {LINE}"><span>{dn}</span><span style="{"color:"+ACC_TEXT+";font-weight:600" if k==TODAY else ""}">{dd}</span></div>' for k, (dn, dd) in enumerate(days))
    def load(h, cap=35):
        pct = int(h / cap * 100)
        col = ORANGE if pct > 90 else MUTED
        return f'<div class="row" style="gap:6px;font-size:11px;color:{FAINT}"><div style="flex:1;height:3px;border-radius:9px;background:{ACTIVE}"><div style="width:{min(pct,100)}%;height:3px;border-radius:9px;background:{col}"></div></div>{h}h</div>'
    def cell(inner, k, pad="6px 4px"):
        bg = "background:rgba(255,255,255,.018);" if k == TODAY else ""
        return f'<div style="border-left:1px solid {LINE};border-bottom:1px solid {LINE};padding:{pad};display:flex;flex-direction:column;gap:3px;{bg}">{inner}</div>'
    def detail(key, h, cells, off=()):
        who = f'<div style="padding:8px 12px 8px 26px;display:flex;flex-direction:column;gap:5px;border-bottom:1px solid {LINE}"><div class="row" style="gap:8px">{ph(key,24)}<span style="font-weight:530;flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{PEOPLE[key][0]}{" (me)" if key=="lea" else ""}</span><button class="ic" style="width:22px;height:22px" aria-label="Sum up this person">{i("eye",13,MUTED)}</button></div>{load(h)}</div>'
        out = who
        for k in range(5):
            if k in off:
                out += cell(card("Day off", "", None, line=True, faded=True), k)
            else:
                out += cell("".join(card(t, m, None, line=True) for t, m in cells.get(k, [])), k)
        return out
    def summary(key, h, hours):
        who = f'<div class="row" style="height:34px;padding:0 12px 0 26px;gap:8px;border-bottom:1px solid {LINE};color:{MUTED}">{ph(key,20)}<span style="flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{PEOPLE[key][0]}</span><span style="font-size:11px;color:{FAINT}">{h}h</span><button class="ic" style="width:22px;height:22px" aria-label="Show in detail">{i("eyeoff",13,FAINT)}</button></div>'
        out = who
        for k, hh in enumerate(hours):
            w = min(int(hh / 7 * 100), 100)
            bar = f'<div class="row" style="gap:6px;height:22px;font-size:11px;color:{FAINT}"><div style="flex:1;height:6px;border-radius:3px;background:{ACTIVE}"><div style="width:{w}%;height:6px;border-radius:3px;background:{"#5a5a5a" if hh <= 7 else ORANGE}"></div></div>{hh}h</div>' if hh else ""
            out += cell(bar, k, "5px 8px")
        return out
    def team_head(name, keys, total, open_=True, n=None):
        car = i("chevD" if open_ else "chevR", 12, FAINT)
        cnt = f'<span style="font-size:11px;color:{FAINT}">{n} people · {total}h</span>'
        return f'<div class="row" style="grid-column:1/-1;height:34px;padding:0 12px;gap:8px;background:{SURF};border-bottom:1px solid {LINE}">{car}{i("users",14,MUTED)}<span style="font-weight:600">{name}</span>{phs(keys,18)}{cnt}<span style="flex:1"></span></div>'
    everyone = f'<div class="row" style="height:34px;padding:0 12px;gap:8px;border-bottom:1px solid {LINE}">{i("users",14,BLUE)}<span style="font-weight:530">Team</span><span style="font-size:11px;color:{FAINT}">everyone</span></div>' + "".join(cell(card(*{2: ("Monthly all-hands","9:30",BLUE)}[k], line=True) if k == 2 else "", k, "5px 4px") for k in range(5))
    body = everyone
    body += detail("lea", 27, {0: [("Kick-off — Site redesign","10:00"),("Brand guidelines","2h")], 1: [("Call Camille Martin","11:00"),("Homepage wireframes","2h")], 2: [("Copy review","1h")], 3: [("Quarterly budget","16:00")], 4: [("Client demo","11:00"),("Copy for the homepage","3h")]})
    body += detail("hugo", 33, {0: [("Retouch key visual","1h"),("Kick-off — Site redesign","10:00")], 1: [("Newsletter December","3h")], 3: [("Navigation and footer","3h"),("Quarterly budget","16:00")], 4: [("Edit — Example Hotels","4h")]})
    body += detail("ines", 14, {1: [("Design tokens","4h")], 2: [("Workshop — Example Print","10:00")]}, off=(3, 4))
    body += team_head("Post-prod", ("noe","maxime","lucas"), 96, True, 3)
    body += detail("noe", 34, {0: [("Edit — Example Hotels","7h")], 1: [("Edit — Example Hotels","7h")], 2: [("Subtitles — Brand film","3h"),("Export masters","3h")], 3: [("Edit — Recruitment videos","7h")], 4: [("Edit — Recruitment videos","7h")]})
    body += detail("maxime", 38, {0: [("Grading — Brand film","8h")], 1: [("Grading — Brand film","8h")], 2: [("Grading review — Example Hotels","14:00"),("Grading — teaser","5h")], 3: [("Shoot the lobby — Example Hotels","4h"),("Grading — teaser","4h")], 4: [("Deliveries","7h")]})
    body += detail("lucas", 24, {0: [("Sound mix — Brand film","6h")], 1: [("Voice-over session","10:00")], 2: [("Sound mix — teaser","6h")], 4: [("Sound mix — Recruitment","4h")]})
    body += team_head("Studio", ("lea","hugo","ines","julie"), 96, False, 6)
    body += team_head("Strategy", ("julie","sarah"), 61, False, 4)
    grid = f'<div style="flex:1;min-height:0;overflow:hidden;display:grid;grid-template-columns:{cols};grid-auto-rows:min-content;align-content:start">{heads}{body}</div>'
    return center(grid, "Week", "Team", right=False)

# ---------- My Tasks: the day's tasks, the selected one on the right ----------
def mytasks():
    def row(done, t, sub, dur, sel=False, sub_n=None, late=False):
        tt = f"text-decoration:line-through;color:{FAINT}" if done else ""
        bx = f'<span style="width:18px;height:18px;border-radius:5px;border:1.5px solid {GREEN if done else LINE2};background:{"color-mix(in srgb,"+GREEN+" 20%,transparent)" if done else "transparent"};display:inline-flex;align-items:center;justify-content:center;flex:none">{i("check",12,GREEN) if done else ""}</span>'
        sn = f'<span class="row" style="gap:4px;font-size:11px;color:{FAINT}">{i("sub",12)}{sub_n}</span>' if sub_n else ""
        bg = f"background:{ACC_SOFT};" if sel else ""
        lt = f'<span style="font-size:11px;color:{RED}">Overdue</span>' if late else ""
        return f'<div class="row" style="height:46px;padding:0 14px;gap:12px;border-bottom:1px solid {LINE};{bg}">{bx}<div style="flex:1;min-width:0"><div style="font-weight:530;{tt}">{t}</div><div class="row" style="gap:8px;font-size:11.5px;color:{FAINT}">{sub}{lt}</div></div>{sn}<span style="font-size:12px;color:{MUTED};width:56px;text-align:right">{dur}</span></div>'
    head = lambda t, n: f'<div class="row" style="height:34px;padding:0 14px;background:{SURF};border-bottom:1px solid {LINE}"><span style="font-weight:600;flex:1">{t}</span><span style="font-size:11px;color:{FAINT}">{n}</span></div>'
    lst = head("Overdue", "1") + row(False, "Send the revised quote", "Example Print · from Hugo", "30 min", late=True)
    lst += head("Today · Tuesday, December 1", "4 · 5h30")
    lst += row(False, "Homepage wireframes", "Site redesign", "2h", True, "2/5")
    lst += row(False, "Call Camille Martin", "11:00 · Example Print", "30 min")
    lst += row(False, "Prepare the client demo", "Site redesign", "2h", sub_n="0/3")
    lst += row(True, "Book the meeting room", "Studio", "15 min")
    lst += head("Tomorrow", "2 · 2h") + row(False, "Copy review", "Site redesign · from Hugo", "1h") + row(False, "Grading notes — Example Hotels", "Brand film", "1h")
    center_html = center(f'<div style="flex:1;min-height:0;overflow:hidden">{lst}</div>', "Day", "My Tasks", "Today, December 1")
    sub = lambda done, t: f'<div class="row" style="height:32px;gap:10px"><span style="width:16px;height:16px;border-radius:4px;border:1.5px solid {GREEN if done else LINE2};display:inline-flex;align-items:center;justify-content:center;background:{"color-mix(in srgb,"+GREEN+" 20%,transparent)" if done else "transparent"}">{i("check",11,GREEN) if done else ""}</span><span style="{"text-decoration:line-through;color:"+FAINT if done else ""}">{t}</span></div>'
    detail = f'''<aside style="width:380px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column;position:relative">{edge("left")}
<div class="row" style="padding:14px 14px 6px;gap:10px;align-items:flex-start"><span style="width:20px;height:20px;border-radius:6px;border:1.5px solid {LINE2};margin-top:2px;flex:none"></span><div style="flex:1"><div style="font-size:16px;font-weight:600">Homepage wireframes</div><div class="row" style="gap:6px;font-size:12px;color:{MUTED}">{i("table",12)}Site redesign · 2h · today</div></div><button class="ic" aria-label="Close">{i("x")}</button></div>
<div style="padding:8px 14px;border-top:1px solid {LINE}"><div class="row" style="height:26px"><span class="lbl" style="flex:1">Subtasks · 2 / 5</span><button class="ic" style="width:22px;height:22px" aria-label="Add a subtask">{i("plus",13)}</button></div>
{sub(True,"Sitemap")}{sub(True,"Hero section")}{sub(False,"Services grid")}{sub(False,"Case studies")}{sub(False,"Contact block")}</div>
<div style="padding:10px 14px;border-top:1px solid {LINE};display:flex;flex-direction:column;gap:6px"><span class="lbl">Notes</span><div style="color:{MUTED};font-size:12.5px;line-height:1.55">Grid of 6 services. Camille's copy arrives Friday: leave the hero text as a placeholder.</div></div>
<div style="padding:10px 14px;border-top:1px solid {LINE};display:flex;flex-direction:column;gap:6px;font-size:12px;color:{MUTED}">
<div class="row" style="gap:8px">{ph("hugo",18)}Added by Hugo Bernard · Nov 28</div><div class="row" style="gap:8px">{i("doc",13)}Wireframe brief</div><div class="row" style="gap:8px">{i("comment",13)}2 comments</div></div>
</aside>'''
    return center_html + detail

if __name__ == "__main__":
    write("Cal-Month", shell2("Calendar — month", "Calendar", sidebar() + month()))
    write("Cal-Team", shell2("Calendar — team", "Calendar", sidebar() + team()))
    write("Cal-MyTasks", shell2("Calendar — my tasks", "Calendar", sidebar() + mytasks(), primary="New"))
