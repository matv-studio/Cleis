from gen import *
from projside import projside
def prow(done, title, proj, pcol, due, dcol, prio, links, who, wcol, sub=""):
    box = i("boxck" if done else "box", 16, GREEN if done else MUTED)
    t = f'text-decoration:line-through;color:{FAINT};' if done else ''
    pr = {"High": RED, "Medium": ORANGE, "Low": MUTED, "": FAINT}[prio]
    lk = "".join(f'<span class="row" style="gap:3px;color:{MUTED};font-size:11px">{i(ic,12)}{n}</span>' for ic, n in links)
    sb = f'<span style="font-size:11px;color:{FAINT};margin-left:6px">{sub}</span>' if sub else ""
    return f'''<div style="display:grid;grid-template-columns:28px minmax(0,1fr) 170px 120px 80px 120px 40px;align-items:center;height:38px;padding:0 12px;border-bottom:1px solid {LINE}">{box}<div style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;{t}">{title}{sb}</div><span><span class="chip" style="background:color-mix(in srgb,{pcol} 16%,#262626);color:{pcol}">{proj}</span></span><span style="color:{dcol};font-size:12px">{due}</span><span class="row" style="gap:5px;font-size:12px;color:{pr}">{i("flag",12,pr) if prio else ""}{prio}</span><span class="row" style="gap:8px">{lk}</span><span class="av" style="background:{wcol}">{who}</span></div>'''
def group(title, n, col=FAINT):
    return f'<div class="row" style="height:34px;padding:0 12px;background:{RAISED};border-bottom:1px solid {LINE};font-size:11px;font-weight:600;color:{col}">{i("chev",12)}<span>{title}</span><span style="color:{FAINT}">{n}</span></div>'
head = f'<div style="display:grid;grid-template-columns:28px minmax(0,1fr) 170px 120px 80px 120px 40px;align-items:center;height:32px;padding:0 12px;border-bottom:1px solid {LINE};font-size:11px;font-weight:530;color:{FAINT}"><span></span><span>Task</span><span>Project</span><span>Due</span><span>Priority</span><span>Linked</span><span></span></div>'
body = head
body += group("Overdue", 1, RED)
body += prow(False,"Send the revised quote","Example Print — catalog",GREEN,"Mon, Nov 30",RED,"High",[("user",1),("doc",1)],"LM",ACC_TEXT,"from Site redesign — review")
body += group("Today", 3, TEXT)
body += prow(False,"Homepage wireframes","Site redesign",PURPLE,"Today",TEXT,"High",[("calendar",1),("doc",2)],"LM",ACC_TEXT,"2 of 5 done")
body += prow(False,"Change the weak password of Office router","Studio",BLUE,"Today",TEXT,"Medium",[("key",1)],"LM",ACC_TEXT,"from Health")
body += prow(False,"Call Camille about the paper stock","Example Print — catalog",GREEN,"Today 11:00",TEXT,"",[("user",1),("calendar",1)],"LM",ACC_TEXT)
body += group("This week", 4, TEXT)
body += prow(False,"Copy for the homepage","Site redesign",PURPLE,"Fri, Dec 4",MUTED,"Medium",[("doc",1)],"LM",ACC_TEXT,"blocked by Homepage wireframes")
body += prow(False,"Renew the Notion licences (5)","Studio",BLUE,"Tue, Dec 1",MUTED,"Low",[("key",1)],"LM",ACC_TEXT)
body += prow(False,"Prepare the 2027 budget review","Accounting 2027",TEAL,"Thu, Dec 3",MUTED,"Medium",[("calendar",1),("table",1)],"LM",ACC_TEXT)
body += prow(False,"Wish Camille a happy birthday","Personal",ACC_TEXT,"Thu, Dec 3",MUTED,"",[("user",1)],"LM",ACC_TEXT,"every year")
body += group("Later", 3, TEXT)
body += prow(False,"Plan the catalog photo shoot","Example Print — catalog",GREEN,"Dec 14",MUTED,"",[("user",2)],"LM",ACC_TEXT)
body += prow(False,"Rotate the shared Wi-Fi password","Studio",BLUE,"Jan 4",MUTED,"Low",[("key",1)],"LM",ACC_TEXT,"every 3 months")
body += group("Done this week", 2)
body += prow(True,"Book the meeting room","Studio",BLUE,"Nov 27",FAINT,"",[],"LM",ACC_TEXT)
seg = "".join(f'<button style="height:24px;padding:0 10px;border:0;border-radius:5px;font:inherit;font-size:12px;cursor:pointer;{"background:"+ACC_SOFT+";color:"+ACC_TEXT if v=="By due date" else "background:transparent;color:"+MUTED}">{v}</button>' for v in ["By due date","By project","By priority"])
toolbar = f'''<div class="row" style="height:44px;flex:none;padding:0 12px;border-bottom:1px solid {LINE};gap:10px">
<span style="font-size:15px;font-weight:600">My tasks</span><span class="chip">11 open</span><span style="flex:1"></span>
<div class="row" style="height:28px;padding:0 8px;border:1px solid {LINE2};border-radius:6px;width:220px;color:{FAINT}">{i("search",13)}<span>Search tasks</span></div>
<button class="btn" style="background:transparent;color:{MUTED}">Filter</button>
<div style="display:flex;padding:2px;border-radius:7px;background:{RAISED}">{seg}</div></div>'''
add = f'<div class="row" style="height:38px;padding:0 12px;color:{FAINT}">{i("plus",14)}<span>Add a task · or press Ctrl+Shift+Space anywhere</span></div>'
center = f'<section style="flex:1;min-width:0;display:flex;flex-direction:column">{toolbar}<div style="flex:1;min-height:0;overflow:hidden">{body}{add}</div></section>'
html = shell("Projects — my tasks", "Projects", projside("mine") + center, primary="New task")
open("project/Tasks.dc.html","w").write(html)
print(len(html))
