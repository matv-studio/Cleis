from kit2 import *
import cal2
from cal_more import field, boxed

# ---------- Contact with Activity ----------
def contact():
    side_items = f'''<aside style="width:220px;flex:none;border-right:1px solid {LINE};background:{SURF};padding:10px 8px;display:flex;flex-direction:column;gap:1px">
{"".join(f'<div class="row" style="height:30px;padding:0 8px;border-radius:6px;gap:8px;{"background:"+ACC_SOFT+";color:"+ACC_TEXT if a else ""}">{i(ic,14)}<span style="flex:1">{t}</span><span style="font-size:12px;color:{FAINT}">{n}</span></div>' if ic else f'<div class="lbl" style="padding:12px 8px 4px">{t}</div>' for ic, t, n, a in [("users","All contacts",42,False),("star","Favorites",6,False),(None,"Groups",None,False),("folder","Clients",6,True),("folder","Suppliers",8,False),("folder","Team",7,False),(None,"From the organisation",None,False),("users","Members",48,False)])}
</aside>'''
    people = [("camille","Example Print","Marketing lead",True),("antoine","Example Print","CEO",False),("nora","Example Bakery","Owner",False),("paul","Example Legal","Lawyer",False),("sarah","Example Hotels","Brand manager",False),("thomas","Example Print","Production",False)]
    rows = ""
    for key, co, role, sel in people:
        bg = f"background:{ACC_SOFT};" if sel else ""
        rows += f'<div style="display:grid;grid-template-columns:minmax(0,1.3fr) minmax(0,1fr) 120px;align-items:center;height:42px;padding:0 16px;border-bottom:1px solid {LINE};{bg}"><span class="row" style="gap:10px">{ph(key,26)}{PEOPLE[key][0]}</span><span style="color:{MUTED}">{co}</span><span style="color:{FAINT};font-size:12px">{role}</span></div>'
    center = f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column">
<div class="row" style="height:50px;padding:0 14px;border-bottom:1px solid {LINE}"><div class="row" style="flex:1;height:30px;padding:0 10px;border-radius:7px;background:{SURF};border:1px solid {LINE2};color:{FAINT}">{i("search",13)}Search contacts</div></div>
<div style="display:grid;grid-template-columns:minmax(0,1.3fr) minmax(0,1fr) 120px;align-items:center;height:30px;padding:0 16px;border-bottom:1px solid {LINE}" class="lbl"><span>Name</span><span>Company</span><span>Role</span></div>{rows}</section>'''
    def group(icon, title, n, items, open_=True):
        car = i("chevD" if open_ else "chevR", 12, FAINT)
        body = "".join(items) if open_ else ""
        return f'''<div style="border-radius:8px;border:1px solid {LINE};background:{BG};overflow:hidden">
<div class="row" style="height:34px;padding:0 10px;gap:8px;cursor:pointer;{"border-bottom:1px solid "+LINE+";" if open_ else ""}">{car}{i(icon,14,MUTED)}<span style="flex:1;font-weight:530">{title}</span><span style="font-size:11px;color:{FAINT}">{n}</span></div>{body}</div>'''
    def it(t, sub, right=""):
        return f'<div class="row" style="min-height:38px;padding:4px 12px 4px 32px;gap:8px"><div style="flex:1;min-width:0"><div style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{t}</div><div style="font-size:11px;color:{FAINT}">{sub}</div></div>{right}</div>'
    count = f'<span style="display:inline-flex;align-items:center;justify-content:center;min-width:18px;height:18px;padding:0 5px;border-radius:5px;background:{HOVER};color:{TEXT};font-size:11px;font-weight:600;margin-left:6px">9</span>'
    tab = lambda t, on, extra="": f'<span class="row" style="height:34px;padding:0 8px;gap:0;color:{ACC_TEXT if on else MUTED};{"border-bottom:2px solid "+ACC_TEXT if on else ""};font-weight:530">{t}{extra}</span>'
    insp = f'''<aside style="width:400px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column">
<div class="row" style="padding:16px 14px 10px;gap:12px">{ph("camille",52)}<div style="flex:1;min-width:0"><div style="font-size:16px;font-weight:600">Camille Martin</div><div style="font-size:12px;color:{MUTED}">Marketing lead · Example Print</div></div><button class="ic" aria-label="More">{i("more")}</button><button class="ic" aria-label="Close">{i("x")}</button></div>
<div class="row" style="padding:0 14px 10px;gap:6px">{"".join(f'<button class="btn" style="background:{RAISED}">{i(ic,13)}{t}</button>' for ic, t in (("calendar","Meet"),("box","Task"),("doc","Note"),("mail","Email")))}</div>
<div class="row" style="padding:0 14px;gap:4px;border-bottom:1px solid {LINE}">{tab("Details",False)}{tab("Activity",True,count)}{tab("History",False)}</div>
<div style="flex:1;min-height:0;overflow:hidden;padding:12px 14px;display:flex;flex-direction:column;gap:8px">
{group("calendar","Meetings","2",[it("Site redesign — review","Mon, Dec 7 · 14:00", f'<span style="font-size:11px;color:{MUTED}">Accepted</span>'), it("Kick-off — Site redesign","Mon, Nov 30 · notes written")])}
{group("box","Tasks","2",[it("Copy for the homepage","Assigned to her · Fri, Dec 4", f'<span style="font-size:11px;color:{FAINT}">Site redesign</span>'), it("Follow up with Camille","Léa Martin · Fri 10:00")])}
{group("doc","Library","2",[], False)}
{group("key","Vault","2",[], False)}
{group("table","Projects","1",[it("Site redesign","Client contact · 8 of 14 tasks done")])}
<div class="row" style="gap:8px;font-size:12px;color:{FAINT};padding:4px 2px">{i("gift",13)}Birthday Dec 14 · in 13 days</div>
</div></aside>'''
    return side_items + center + insp

# ---------- Ctrl+K ----------
def search():
    def g(t): return f'<div class="lbl" style="padding:10px 14px 4px">{t}</div>'
    def r(icon, t, sub, sel=False, img=None):
        lead = img if img else f'<span style="width:22px;display:inline-flex;justify-content:center">{i(icon,15,MUTED)}</span>'
        return f'<div class="row" style="height:38px;padding:0 14px;gap:10px;{"background:"+ACTIVE+";" if sel else ""}">{lead}<span style="flex:1"><b style="font-weight:600">{t}</b></span><span style="font-size:11px;color:{FAINT}">{sub}</span>{i("chevR",12,FAINT) if sel else ""}</div>'
    inner = f'''<div class="row" style="height:52px;padding:0 16px;gap:10px;border-bottom:1px solid {LINE}">{i("search",16,MUTED)}<span style="font-size:16px">camille</span><span style="width:1.5px;height:20px;background:{ACC_TEXT}"></span><span style="flex:1"></span><span class="chip">Everything</span></div>
{g("Contacts")}{r("user","Camille Martin","Example Print · contact",True,ph("camille",22))}
{g("Calendar")}{r("phone","Call Camille Martin","Today 11:00")}{r("users","Site redesign — review","Mon, Dec 7")}
{g("Tasks")}{r("box","Copy for the homepage","Camille · Fri, Dec 4")}
{g("Library")}{r("doc","Kick-off — notes","mentions Camille")}{r("doc","Brief v3.pdf","Clients / Example Print")}
{g("Vault")}{r("key","Example Print — intranet","login camille@example-print.com")}
<div class="row" style="height:38px;padding:0 14px;border-top:1px solid {LINE};margin-top:6px;gap:14px;font-size:11px;color:{FAINT}"><span>↑↓ to move</span><span>↵ to open</span><span>Tab to filter by type</span><span style="flex:1"></span><span>Esc</span></div>'''
    return scrim() + popover(inner, 400, 90, 640)

# ---------- Quick capture (calmer) ----------
def capture():
    tok = lambda t: f'<span style="border-bottom:1.5px solid {ACC_TEXT};padding:0 1px">{t}</span>'
    def chip(lead, t, sub=None):
        s = f'<span style="color:{FAINT};font-weight:400">{sub}</span>' if sub else ""
        return f'<span class="row" style="gap:6px;height:28px;padding:0 10px 0 6px;border-radius:7px;background:{RAISED};border:1px solid {LINE2}">{lead}<span style="font-weight:530">{t}</span>{s}</span>'
    def win(mode, text, chips, extra, foot):
        segs = seg(["Task", "Event", "Note"], mode)
        return f'''<div style="width:680px;border-radius:12px;background:{SURF};border:1px solid {LINE2};box-shadow:0 24px 64px rgba(0,0,0,.55);overflow:hidden">
<div class="row" style="padding:12px 14px 0;gap:10px">{segs}<span style="flex:1"></span><span style="font-size:12px;color:{FAINT}">Example Studio</span></div>
<div style="padding:14px 16px 10px;font-size:19px;line-height:1.55">{text}<span style="display:inline-block;width:1.5px;height:20px;background:{ACC_TEXT};vertical-align:-4px;margin-left:2px"></span></div>
<div class="row" style="padding:0 16px 12px;flex-wrap:wrap;gap:6px">{chips}</div>{extra}
<div class="row" style="height:42px;padding:0 14px;border-top:1px solid {LINE};background:{BG};font-size:12px;color:{FAINT};gap:12px">{foot}<span style="flex:1"></span><span>Tab next field</span><span>Esc close</span><button class="btn" style="background:{ACC};color:#000;height:26px">Create ↵</button></div></div>'''
    w1 = win("Task", f'Follow up with {tok("@Camille")} {tok("Friday 10:00")} {tok("#Site redesign")} {tok("1h")}',
             chip(ph("camille",18), "Camille Martin", "contact") + chip(i("calendar",14,MUTED), "Fri, Dec 4 · 10:00") + chip(i("table",14,MUTED), "Site redesign") + chip(i("clock",14,MUTED), "1h") + chip(ph("lea",18), "Me"), "", "Shown in your calendar on Friday")
    pick = lambda key, sub, sel: f'<div class="row" style="height:36px;padding:0 10px;border-radius:6px;gap:10px;{"background:"+ACTIVE+";" if sel else ""}">{ph(key,22)}<span style="flex:1">{PEOPLE[key][0]}</span><span style="font-size:11px;color:{FAINT}">{sub}</span></div>'
    extra = f'''<div style="margin:0 16px 12px;padding:4px;border-radius:8px;background:{RAISED};border:1px solid {LINE2}">{pick("nora","Contact · Example Bakery",True)}{pick("noe","Member · Post-prod",False)}</div>'''
    w2 = win("Event", f'Lunch with {tok("@No")} tomorrow 12:30', chip(i("calendar",14,MUTED), "Wed, Dec 2 · 12:30 – 13:30") + chip(i("lock",14,MUTED), "Mine"), extra, "You are free at 12:30")
    cap = lambda t: f'<div style="font-size:12px;color:{MUTED}">{t}</div>'
    return HEAD.replace('{title}', 'Quick capture') + f'''<div style="width:100%;height:900px;position:relative;overflow:hidden;background:radial-gradient(1200px 700px at 30% 20%,#2a2620,#141414);font-family:Geist,system-ui,sans-serif;font-size:13px;color:{TEXT};line-height:1.45">
<div style="position:absolute;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:14px">{cap("Ctrl + Alt + N from any app")}{w1}<div style="height:12px"></div>{cap("Same window: an event, choosing who “@No” is")}{w2}</div></div>''' + TAIL.format(h=900)

# ---------- Health creates a task ----------
def health():
    side = f'''<aside style="width:220px;flex:none;border-right:1px solid {LINE};background:{SURF};padding:10px 8px;display:flex;flex-direction:column;gap:1px">
{"".join(f'<div class="row" style="height:30px;padding:0 8px;border-radius:6px;gap:8px;{"background:"+ACC_SOFT+";color:"+ACC_TEXT if a else ""}">{i(ic,14)}<span style="flex:1">{t}</span><span style="font-size:12px;color:{FAINT}">{n}</span></div>' for ic, t, n, a in [("shield","Overview","",False),("key","Weak",3,True),("refresh","Reused",2,False),("clock","Old",5,False),("lock","Without 2FA",4,False)])}</aside>'''
    rows = [("Office router","admin","Example Studio · Network","hugo",True),("Example Print — FTP","studio","Clients","lea",False),("Old newsletter tool","contact@","Private","lea",False)]
    body = ""
    for n, u, sp, own, sel in rows:
        bg = f"background:{ACC_SOFT};" if sel else ""
        body += f'<div style="display:grid;grid-template-columns:minmax(0,1.4fr) minmax(0,1fr) 160px 150px;align-items:center;height:44px;padding:0 18px;border-bottom:1px solid {LINE};{bg}"><span class="row" style="gap:9px">{i("key",14,MUTED)}<span style="font-weight:530">{n}</span><span style="font-size:12px;color:{FAINT}">{u}</span></span><span style="color:{MUTED};font-size:12px">{sp}</span><span class="row" style="gap:7px">{ph(own,20)}<span style="font-size:12px;color:{MUTED}">{PEOPLE[own][0]}</span></span><span style="font-size:12px;color:{ORANGE}">Weak · 6 characters</span></div>'
    center = f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column;position:relative">
<div class="row" style="height:56px;padding:0 18px;border-bottom:1px solid {LINE}"><span style="font-size:17px;font-weight:600;flex:1">Weak passwords</span><button class="btn" style="background:{RAISED}">{i("box",13)}Make tasks for all</button></div>
<div style="display:grid;grid-template-columns:minmax(0,1.4fr) minmax(0,1fr) 160px 150px;align-items:center;height:30px;padding:0 18px;border-bottom:1px solid {LINE}" class="lbl"><span>Item</span><span>Space</span><span>Owner</span><span>Problem</span></div>{body}
{popover(f"""<div style="padding:12px 14px;display:flex;flex-direction:column;gap:6px"><div style="font-weight:600">Task: change the password of Office router</div>
{field("Assignee", ph("hugo",20) + "Hugo Bernard <span style='font-size:11px;color:" + FAINT + "'>owner</span>")}
{field("Due", boxed("Fri, Dec 4", icon="calendar") + boxed("15 min"))}
{field("Project", f'<span style="color:{FAINT}">None</span>')}
<div class="row" style="gap:6px;font-size:11px;color:{FAINT}">{i("check",12,GREEN)}Done by itself when the password changes.</div></div>
<div class="row" style="height:44px;padding:0 14px;border-top:1px solid {LINE};gap:8px"><span style="flex:1"></span><button class="btn" style="background:{RAISED}">Cancel</button><button class="btn" style="background:{ACC};color:#000">Create the task</button></div>""", 360, 150, 420)}</section>'''
    return side + center

if __name__ == "__main__":
    write("Contact", shell2("Contacts — Camille Martin", "Contacts", contact(), primary="New contact"))
    write("Search", shell2("Search", "Calendar", cal2.sidebar() + cal2.center(cal2.week_grid()) + cal2.right_panel() + search()))
    open("project/Capture.dc.html", "w").write(capture())
    write("Health-Task", shell2("Health — weak passwords", "Health", health(), primary=None))
