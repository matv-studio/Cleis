from cal2 import *

def field(label, body, h=32):
    return f'<div style="display:grid;grid-template-columns:92px minmax(0,1fr);align-items:center;min-height:{h}px;gap:8px"><span style="color:{MUTED};font-size:12px">{label}</span><div class="row" style="gap:6px;flex-wrap:wrap">{body}</div></div>'

def boxed(t, w=None, icon=None):
    ic = i(icon, 13, MUTED) if icon else ""
    ww = f"width:{w}px;" if w else ""
    return f'<span class="row" style="gap:6px;height:28px;padding:0 9px;border-radius:6px;background:{BG};border:1px solid {LINE2};{ww}">{ic}{t}</span>'

def pchip(key, extra=""):
    return f'<span class="row" style="gap:5px;height:26px;padding:0 8px 0 3px;border-radius:999px;background:{RAISED};border:1px solid {LINE}">{ph(key,20)}<span style="font-size:12px">{PEOPLE[key][0].split()[0]}</span>{extra}</span>'

# ---------- People picker (large organisation) ----------
def picker():
    def grp(name, n, keys, on=False, open_=False, members=""):
        car = i("chevD" if open_ else "chevR", 12, FAINT)
        body = f'<div class="row" style="height:34px;padding:0 10px;gap:8px">{car}{check(on, "#d4d4d4")}{i("users",14,MUTED)}<span style="flex:1;font-weight:530">{name}</span>{phs(keys,18)}<span style="font-size:11px;color:{FAINT};width:22px;text-align:right">{n}</span></div>'
        return body + members
    def mem(key, on, role, col):
        return f'<div class="row" style="height:32px;padding:0 10px 0 48px;gap:8px">{check(on, "#d4d4d4")}{ph(key,20)}<span style="flex:1">{PEOPLE[key][0]}</span><span style="font-size:11px;color:{FAINT}">{role}</span></div>'
    inner = f'''<div style="padding:12px 12px 8px;display:flex;flex-direction:column;gap:8px">
<div class="row"><span style="font-weight:600;flex:1">Show calendars</span><span style="font-size:11px;color:{FAINT}">48 members</span></div>
<div class="row" style="height:32px;padding:0 10px;border-radius:7px;background:{BG};border:1px solid {ACC};color:{TEXT}">{i("search",13,MUTED)}<span>No</span><span style="width:1.5px;height:16px;background:{ACC_TEXT}"></span></div></div>
<div class="lbl" style="padding:2px 14px 4px">Matches · 2</div>
{mem("noe", False, "Post-prod", GREEN)}
<div class="row" style="height:32px;padding:0 10px 0 48px;gap:8px;color:{MUTED}">{check(False)}{ph("nora",20)}<span style="flex:1">Nora Lefèvre</span><span style="font-size:11px;color:{FAINT}">contact · no calendar</span></div>
<div style="height:1px;background:{LINE};margin:6px 0"></div>
<div class="lbl" style="padding:2px 14px 4px">Groups</div>
{grp("Post-prod", 3, ("noe","maxime","lucas"), False, True, mem("noe", False, "Editor", GREEN) + mem("maxime", True, "Colourist", BLUE) + mem("lucas", False, "Sound", ORANGE))}
{grp("Strategy", 4, ("julie","ines","sarah"), False)}
{grp("Studio", 6, ("hugo","ines","lea"), False)}
{grp("Direction", 2, ("antoine","paul"), False)}
<div class="row" style="height:42px;padding:0 12px;border-top:1px solid {LINE};margin-top:6px;gap:8px;font-size:12px;color:{MUTED}">{i("plus",13)}Save what is shown as a group<span style="flex:1"></span><span>Esc</span></div>'''
    pop = popover(inner, 228, 300, 380)
    note = f'<div style="position:absolute;left:228px;top:262px;z-index:5;font-size:11px;color:{FAINT}" class="row">{i("eye",12)}Only the people you tick go to the sidebar; groups stay one line.</div>'
    return pop

def sharing_pop():
    def opt(t, sub, on):
        return f'<div class="row" style="align-items:flex-start;gap:10px;padding:8px 10px;border-radius:7px;{"background:"+ACC_SOFT if on else ""}"><span style="width:14px;height:14px;border-radius:9px;border:1.5px solid {ACC_TEXT if on else LINE2};display:inline-flex;align-items:center;justify-content:center;margin-top:2px">{"<span style=\"width:6px;height:6px;border-radius:9px;background:"+ACC_TEXT+"\"></span>" if on else ""}</span><div><div style="font-weight:530">{t}</div><div style="font-size:11px;color:{FAINT}">{sub}</div></div></div>'
    inner = f'''<div style="padding:12px;display:flex;flex-direction:column;gap:4px"><div style="font-weight:600;padding:0 2px 6px">My calendar on other screens</div>
{opt("Members of Example Studio","They can tick you in People and see your events and tasks.",True)}
{opt("Busy times only","They see “Busy”, never titles or people.",False)}
{opt("Nobody","Your calendar stays on your screen.",False)}
<div class="row" style="padding:8px 2px 0;font-size:11px;color:{FAINT};gap:6px">{i("lock",12)}Private events stay hidden whatever you choose.</div></div>'''
    return popover(f'<div class="row" style="padding:10px 14px 0;font-size:11px;color:{FAINT};gap:6px">{i("calendar",12)}Right-click on My calendar</div>' + inner, 628, 230, 340)

# ---------- New: one form for events and tasks ----------
def todo_toggle(on):
    tip = "To do: has a checkbox, goes to My Tasks. Click to change."
    if on:
        return f'<span title="{tip}" style="width:22px;height:22px;border-radius:7px;border:1.5px solid {ACC_TEXT};background:{ACC_SOFT};display:inline-flex;align-items:center;justify-content:center;flex:none">{i("check",13,ACC_TEXT)}</span>'
    return f'<span title="{tip}" style="width:22px;height:22px;border-radius:7px;border:1.5px dashed {LINE2};display:inline-flex;align-items:center;justify-content:center;flex:none"></span>'

def plus_pill():
    return f'<button class="ic" aria-label="Add people" style="width:26px;height:26px;border-radius:999px;border:1px dashed {LINE2};background:transparent">{i("plus",13,MUTED)}</button>'

def reminder(on, when="15 min before"):
    sel = boxed(when, icon="bell") if on else ""
    return switch(on) + sel

def colour_row(sel=None):
    sw = lambda c: f'<span title="Colour" style="width:18px;height:18px;border-radius:9px;background:{c};{"box-shadow:0 0 0 2px "+SURF+",0 0 0 3.5px "+TEXT if c==sel else ""}"></span>'
    none = f'<span title="No colour" style="width:18px;height:18px;border-radius:9px;border:1.5px solid {LINE2};position:relative;overflow:hidden;{"box-shadow:0 0 0 2px "+SURF+",0 0 0 3.5px "+TEXT if sel is None else ""}"><span style="position:absolute;left:-3px;top:7px;width:24px;height:1.5px;background:{LINE2};transform:rotate(-45deg)"></span></span>'
    return f'<span class="row" style="gap:8px">{none}{sw(ACC_TEXT)}{sw(TEAL)}{sw(PURPLE)}{sw(BLUE)}{sw(GREEN)}{sw(ORANGE)}{sw("#e98bb5")}</span>'

def new_form(kind, title, when, repeat, cal, people, project, rem_on, rem_when, free=True, foot="Create", people_label="People"):
    busy = ""
    if free:
        for who, blocks in (("lea", [(0, 18), (72, 14)]), ("hugo", [(10, 30), (70, 20)]), ("maxime", [(30, 22)])):
            bl = "".join(f'<span style="position:absolute;left:{a}%;width:{w}%;top:4px;bottom:4px;border-radius:3px;background:{ACTIVE}"></span>' for a, w in blocks)
            busy += f'<div class="row" style="gap:8px;height:24px">{ph(who,18)}<div style="flex:1;position:relative;height:24px;border-radius:4px;background:{BG}">{bl}<span style="position:absolute;left:55.5%;width:11.1%;top:2px;bottom:2px;border-radius:3px;border:1.5px solid {ACC_TEXT}"></span></div></div>'
        hours = "".join(f'<span style="position:absolute;left:{(h-9)/9*100:.1f}%;transform:translateX(-50%);font-size:10px;color:{FAINT}">{h}</span>' for h in (9,11,13,15,17))
        busy = f'<div style="margin:0 0 0 100px;padding:8px 10px;border-radius:8px;background:{RAISED};border:1px solid {LINE};display:flex;flex-direction:column;gap:3px">{busy}<div style="margin-left:26px;position:relative;height:14px">{hours}</div></div>'
    calrow = field("Calendar", seg(["Mine","Team","Selected people"], cal, 11)) if cal else ""
    return f'''<div style="padding:12px 14px 10px;display:flex;flex-direction:column;gap:8px">
<div class="row" style="gap:10px">{seg(["Event","Task"], kind, 12)}<span style="flex:1"></span><button class="ic" aria-label="Open in full">{i("expand",13)}</button><button class="ic" aria-label="Close">{i("x",13)}</button></div>
<div style="font-size:17px;font-weight:600;padding:2px 0">{title}</div>
{field("When", when)}
{field("Repeat", boxed(repeat, icon="repeat"))}
{calrow}
{field(people_label, people + plus_pill(), 34)}
{busy}
{field("Project", boxed(project, icon="folder") if project else f'<span style="color:{FAINT}">None</span>')}
{field("Colour", colour_row())}
{field("Reminder", reminder(rem_on, rem_when))}
</div>
<div class="row" style="height:46px;padding:0 14px;border-top:1px solid {LINE};gap:8px"><span style="flex:1"></span><button class="btn" style="background:{RAISED}">Cancel</button><button class="btn" style="background:{ACC};color:#000">{foot}</button></div>'''

def new_event():
    ev = new_form("Event", "Grading review — Example Hotels",
                  boxed("Wed, Dec 2", icon="calendar") + boxed("14:00") + f'<span style="color:{FAINT}">–</span>' + boxed("15:00"),
                  "Never", "Selected people", pchip("lea") + pchip("hugo") + pchip("maxime"), "Example Hotels — film", True, "15 min before", True, "Create and invite")
    edit = f'<span title="Assignees can edit the task" class="row" style="gap:4px;font-size:11px;color:{FAINT}">{i("users",12)}can edit</span>'
    tk = new_form("Task", "Shoot the lobby — Example Hotels",
                  boxed("Thu, Dec 3", icon="calendar") + boxed("Anytime") + boxed("4h", icon="clock"),
                  "Never", None, pchip("hugo") + pchip("maxime") + edit, "Example Hotels — film", False, "", False, "Create", "Assignees")
    return popover(ev, 250, 110, 500) + popover(tk, 790, 110, 500)

def new_menu():
    item = lambda ic, t, k, sel=False: f'<div class="row" style="height:34px;padding:0 10px;border-radius:6px;gap:10px;{"background:"+ACTIVE+";" if sel else ""}">{i(ic,15,MUTED)}<span style="flex:1">{t}</span><span style="font-size:11px;color:{FAINT}">{k}</span></div>'
    inner = f'''<div style="padding:4px">{item("calendar","Event","E",True)}{item("box","Task","T")}<div style="height:1px;background:{LINE};margin:4px 6px"></div>{item("spark","Quick capture","Ctrl Alt N")}</div>'''
    return popover(inner, 0, 2, 230, "left:auto;right:8px;top:2px")

# ---------- Meeting, opened from a card ----------
def meeting_panel():
    def att(key, rep, col, role=""):
        r = f'<span style="font-size:11px;color:{col}">{rep}</span>'
        return f'<div class="row" style="height:32px;gap:9px">{ph(key,22)}<span style="flex:1">{PEOPLE[key][0]}<span style="color:{FAINT};font-size:11px">{role}</span></span>{r}</div>'
    return f'''<aside style="width:360px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column">
<div class="row" style="padding:12px 12px 4px;align-items:flex-start"><div style="flex:1;min-width:0"><div style="font-size:16px;font-weight:600">Kick-off — Site redesign</div><div style="font-size:12px;color:{MUTED}">Mon, Nov 30 · 10:00 – 11:00</div></div><button class="ic" aria-label="More">{i("more")}</button><button class="ic" aria-label="Close">{i("x")}</button></div>
<div class="row" style="padding:6px 12px 10px;gap:6px"><button class="btn" style="background:{ACC};color:#000">{i("video",13,"#000")}Join</button><button class="btn" style="background:{RAISED}">{i("doc",13)}Notes</button><span style="flex:1"></span><span style="font-size:11px;color:{FAINT}" class="row">{i("lock",11)}Selected people</span></div>
<div style="padding:4px 14px;display:flex;flex-direction:column;gap:2px;border-top:1px solid {LINE}">
<div class="row" style="height:30px"><span class="lbl" style="flex:1">People · 4</span><span style="font-size:11px;color:{FAINT}">3 yes · 1 waiting</span></div>
{att("lea","Organiser",FAINT)}{att("hugo","Yes",MUTED)}{att("ines","Yes",MUTED)}{att("camille","Waiting",ORANGE," · contact")}</div>
<div style="padding:8px 14px;border-top:1px solid {LINE};display:flex;flex-direction:column;gap:6px">
<div class="row" style="height:24px"><span class="lbl" style="flex:1">Notes</span><span style="font-size:11px;color:{FAINT}">Client review template</span></div>
<div style="padding:10px 12px;border-radius:8px;background:{RAISED};border:1px solid {LINE};display:flex;flex-direction:column;gap:6px">
<div class="row" style="gap:8px">{i("doc",14,MUTED)}<span style="flex:1;font-weight:530">Kick-off — notes</span><span style="font-size:11px;color:{FAINT}">edited 5 min ago</span></div>
<div style="font-size:12px;color:{MUTED};line-height:1.55">Agenda before the meeting, minutes after it: one page, filled as you go.</div>
<div class="row" style="gap:8px;font-size:12px">{i("box",13,MUTED)}Homepage wireframes<span style="flex:1"></span>{ph("lea",16)}<span style="color:{FAINT}">Today</span></div>
<div class="row" style="gap:8px;font-size:12px">{i("box",13,MUTED)}Copy for the homepage<span style="flex:1"></span>{ph("camille",16)}<span style="color:{FAINT}">Dec 4</span></div></div></div>
<div style="padding:8px 14px;border-top:1px solid {LINE};display:flex;flex-direction:column;gap:4px;font-size:12px;color:{MUTED}">
<div class="row" style="gap:8px">{i("pin",13)}Meeting room · Studio</div><div class="row" style="gap:8px">{i("folder",13)}Site redesign</div><div class="row" style="gap:8px">{i("bell",13)}15 min before</div></div>
</aside>'''

# ---------- Settings › Calendar ----------
def settings_cal():
    nav_items = [("My account", None), ("Profile", 0), ("Security", 0), ("Preferences", 0), ("Autofill", 0), ("Shortcuts", 0), ("Calendar", 1), ("Library files", 0), ("Sync & backups", 0), ("Example Studio", None), ("Members", 0), ("Security policy", 0), ("Server", 0)]
    nav = ""
    for t, a in nav_items:
        if a is None:
            nav += f'<div class="lbl" style="padding:12px 10px 4px">{t}</div>'
        else:
            st = f"background:{ACC_SOFT};color:{ACC_TEXT};" if a else ""
            nav += f'<div class="row" style="height:30px;padding:0 10px;border-radius:6px;{st}">{t}</div>'
    def sec(title, body):
        return f'<div style="display:flex;flex-direction:column;gap:2px"><div style="font-weight:600;padding:6px 0 6px">{title}</div><div style="border-radius:10px;background:{SURF};border:1px solid {LINE};overflow:hidden">{body}</div></div>'
    def row(label, right, tip=None, last=False):
        b = "" if last else f"border-bottom:1px solid {LINE};"
        return f'<div class="row" style="min-height:44px;padding:0 14px;{b}"><span style="flex:1">{label}</span>{right}</div>'
    days = "".join(f'<span style="width:28px;height:26px;border-radius:6px;display:inline-flex;align-items:center;justify-content:center;font-size:12px;{"background:"+ACC_SOFT+";color:"+ACC_TEXT if k<5 else "background:"+BG+";color:"+FAINT};border:1px solid {LINE}">{d}</span>' for k, d in enumerate("MTWTFSS"))
    sw = lambda c, on=False: f'<span style="width:16px;height:16px;border-radius:9px;background:{c};{"box-shadow:0 0 0 2px "+BG+",0 0 0 3.5px "+TEXT if on else ""}"></span>'
    swatches = lambda sel: f'<span class="row" style="gap:7px">{sw(FROM, sel==0)}{sw("#e98bb5", sel==1)}{sw(GREEN, sel==2)}{sw(BLUE, sel==3)}{sw(MUTED, sel==4)}</span>'
    ext = lambda ic, t, sub, st: f'<div class="row" style="min-height:48px;padding:0 14px;border-bottom:1px solid {LINE};gap:10px">{i(ic,15,MUTED)}<div style="flex:1"><div>{t}</div><div style="font-size:11px;color:{FAINT}">{sub}</div></div><span style="font-size:11px;color:{FAINT}">{st}</span><button class="ic" aria-label="More">{i("more")}</button></div>'
    content = f'''<div style="flex:1;min-width:0;overflow:hidden;padding:20px 32px"><div style="max-width:720px;display:flex;flex-direction:column;gap:18px">
<div style="font-size:20px;font-weight:600">Calendar</div>
{sec("Week", row("Working days", f'<span class="row" style="gap:4px">{days}</span>') + row("Show weekends", switch(False)) + row("Week starts on", boxed("Monday", icon="chev")) + row("Default duration of a task", boxed("1h"), last=True))}
{sec("My calendar on other screens", row("Who can show it", boxed("Members of Example Studio", icon="chev")) + row("Private events", f'<span style="font-size:12px;color:{FAINT}">Always hidden</span>', last=True))}
{sec(f'Organisation events <span style="font-weight:400;font-size:11px;color:{FAINT}">· admins</span>', row("Name of the calendar", boxed("Team", 160)) + row("Colour", swatches(3), last=True))}
{sec("From Cleis", row(f'<span class="row" style="gap:8px">{i("calendar",14,MUTED)}Task due dates</span>', swatches(0)) + row(f'<span class="row" style="gap:8px">{i("flag",14,MUTED)}Milestones</span>', swatches(0)) + row(f'<span class="row" style="gap:8px">{i("key",14,MUTED)}Renewals</span>', swatches(0)) + row(f'<span class="row" style="gap:8px">{i("gift",14,MUTED)}Birthdays</span>', swatches(1), last=True))}
{sec("Other calendars", ext("calendar","Public holidays — France","Subscription to an .ics address · read only","Updated 2 h ago") + ext("cloud","Microsoft 365 — Outlook and Teams","lea@example-studio.com · read only · Teams meetings with their Join link","Synced 4 min ago") + ext("cloud","iCloud — Personal","CalDAV · read only","Synced") + f'<div class="row" style="height:44px;padding:0 14px;gap:8px;color:{MUTED}">{i("plus",13)}Add a calendar<span style="flex:1"></span><span style="font-size:11px;color:{FAINT}">Outlook, Google, iCloud, .ics address</span></div>')}
</div></div>'''
    side = f'<aside style="width:220px;flex:none;border-right:1px solid {LINE};background:{SURF};padding:10px 8px;display:flex;flex-direction:column;gap:1px">{nav}</aside>'
    return side + content

# ---------- Notifications: the bell, nothing outside the app ----------
def bell_panel():
    def quick(sel=None):
        out = ""
        for t in ("Yes", "Maybe", "No", "Other time"):
            on = t == sel
            out += f'<button class="btn" style="height:26px;padding:0 10px;font-size:12px;background:{ACC if on else RAISED};color:{"#000" if on else TEXT}">{t}</button>'
        return f'<div class="row" style="gap:5px;margin-top:6px">{out}</div>'
    def item(lead, title, sub, extra="", unread=True, when=""):
        dot = f'<span style="width:6px;height:6px;border-radius:9px;background:{ACC_TEXT};flex:none;margin-top:8px"></span>' if unread else '<span style="width:6px;flex:none"></span>'
        return f'<div style="display:flex;gap:10px;padding:10px 14px;border-bottom:1px solid {LINE}">{dot}{lead}<div style="flex:1;min-width:0"><div class="row"><span style="flex:1;font-weight:530">{title}</span><span style="font-size:11px;color:{FAINT}">{when}</span></div><div style="font-size:12px;color:{MUTED}">{sub}</div>{extra}</div></div>'
    other = f'''<div style="margin-top:8px;padding:8px;border-radius:8px;background:{BG};border:1px solid {LINE};display:flex;flex-direction:column;gap:6px">
<div class="row" style="gap:6px">{boxed("Thu, Dec 3", icon="calendar")}{boxed("17:00")}<span class="row" style="gap:4px;font-size:11px;color:{GREEN}">{i("check",12,GREEN)}free</span></div>
<div class="row" style="gap:6px"><span style="flex:1;font-size:12px;color:{FAINT}">Add a word…</span><button class="btn" style="height:26px;background:{ACC};color:#000">Send</button></div></div>'''
    inner = f'''<div class="row" style="height:44px;padding:0 14px;border-bottom:1px solid {LINE}"><span style="font-weight:600;flex:1">Notifications</span><a href="#" style="font-size:12px">Mark all read</a></div>
<div class="lbl" style="padding:8px 14px 2px">Today</div>
{item(ph("hugo",28), "Quarterly budget", "Hugo invites you · Thu, Dec 3 · 16:00 – 17:00", quick() , True, "9:12")}
{item(ph("ines",28), "Design review", "Inès invites you · Fri, Dec 4 · 10:00", quick("Other time") + other, True, "8:40")}
{item(f'<span style="width:28px;height:28px;border-radius:8px;background:{RAISED};display:inline-flex;align-items:center;justify-content:center;flex:none">{i("bell",14,MUTED)}</span>', "Call Camille Martin in 10 min", "11:00 · Example Print", f'<div class="row" style="gap:5px;margin-top:6px"><button class="btn" style="height:26px;font-size:12px;background:{RAISED}">Open</button><button class="btn" style="height:26px;font-size:12px;background:{RAISED}">In 5 min</button></div>', True, "10:50")}
<div class="lbl" style="padding:8px 14px 2px">Earlier</div>
{item(ph("hugo",28), "Copy review", "Hugo added a task for you · Wed · 1h", "", False, "Mon")}
{item(ph("ines",28), "Inès mentioned you", "Kick-off — notes · “@Léa can you check the sitemap?”", "", False, "Mon")}'''
    return popover(inner, 0, 50, 400, "left:auto;right:150px")

if __name__ == "__main__":
    import cal_views
    # People picker over the week
    write("Cal-People", shell2("Calendar — show colleagues", "Calendar", sidebar() + center(week_grid()) + right_panel() + picker() + sharing_pop()))
    write("Cal-New", shell2("Calendar — new event", "Calendar", sidebar() + center(week_grid()) + right_panel() + scrim() + new_event()))
    write("Cal-Meeting", shell2("Calendar — meeting", "Calendar", sidebar() + center(week_grid()) + meeting_panel()))
    write("Settings-Calendar", shell2("Settings — Calendar", "Settings", settings_cal(), primary=None, h=1180))
    write("Cal-NewMenu", shell2("Calendar — New", "Calendar", sidebar() + center(week_grid()) + right_panel() + new_menu(), new_open=True))
    write("Notifications", shell2("Calendar — notifications", "Calendar", sidebar() + center(week_grid()) + right_panel() + bell_panel(), bell=3, bell_open=True))
