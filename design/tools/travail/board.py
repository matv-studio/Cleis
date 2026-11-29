from gen import *
from projside import projside
def card(title, who, wcol, due, dcol, links, extra="", sel=False):
    lk = "".join(f'<span class="row" style="gap:3px;color:{MUTED};font-size:11px">{i(ic,12)}{n}</span>' for ic, n in links)
    ring = f"box-shadow:0 0 0 1.5px {ACC_TEXT};" if sel else ""
    return f'''<div style="padding:10px;border-radius:8px;background:{RAISED};border:1px solid {LINE};display:flex;flex-direction:column;gap:8px;{ring}"><div style="font-weight:530">{title}</div>{extra}<div class="row" style="gap:8px">{lk}<span style="flex:1"></span><span style="font-size:11px;color:{dcol}">{due}</span><span class="av" style="background:{wcol};width:20px;height:20px">{who}</span></div></div>'''
def col(name, n, cat, cards):
    dot = {"todo": MUTED, "doing": BLUE, "review": ORANGE, "done": GREEN}[cat]
    return f'''<div style="flex:1;min-width:0;display:flex;flex-direction:column;gap:8px"><div class="row" style="height:28px;padding:0 4px"><span style="width:8px;height:8px;border-radius:9px;background:{dot}"></span><span style="font-weight:600">{name}</span><span style="color:{FAINT}">{n}</span><span style="flex:1"></span>{i("plus",13,FAINT)}</div>{cards}</div>'''
sub = lambda a, b: f'<div class="row" style="gap:6px;font-size:11px;color:{MUTED}"><div style="flex:1;height:4px;border-radius:9px;background:{ACTIVE}"><div style="width:{int(a/b*100)}%;height:4px;border-radius:9px;background:{GREEN}"></div></div>{a}/{b}</div>'
lab = lambda t, c: f'<div><span class="chip" style="background:color-mix(in srgb,{c} 16%,#262626);color:{c}">{t}</span></div>'
todo = card("Copy for the homepage","CM","#e98bb5","Dec 4",MUTED,[("doc",1)],f'<div style="font-size:11px;color:{ORANGE}" class="row">{i("link",11,ORANGE)}Blocked by Homepage wireframes</div>') + card("Pick the photo library","IR",TEAL,"Dec 9",MUTED,[("key",1)]) + card("Legal notice page","HB",BLUE,"Dec 11",MUTED,[])
doing = card("Homepage wireframes","LM",ACC_TEXT,"Today",TEXT,[("calendar",1),("doc",2)],sub(2,5),True) + card("Design tokens for the site","IR",TEAL,"Dec 3",MUTED,[("doc",1)],lab("Design",PURPLE))
review = card("Navigation and footer","HB",BLUE,"Dec 2",MUTED,[("doc",1),("user",1)],lab("Waiting for client",ORANGE))
done = f'''<div style="padding:10px;border-radius:8px;border:1px dashed {LINE2};color:{MUTED};font-size:12px" class="row">{i("chev",12)}8 done tasks</div>'''
cols = col("To do",3,"todo",todo)+col("In progress",2,"doing",doing)+col("In review",1,"review",review)+col("Done",8,"done",done)
views = "".join(f'<span class="row" style="gap:6px;height:34px;padding:0 10px;{"color:"+ACC_TEXT+";border-bottom:2px solid "+ACC_TEXT if v=="Board" else "color:"+MUTED};font-weight:530">{i(ic,13)}{v}</span>' for v, ic in [("List","list"),("Board","board"),("Timeline","timeline"),("Calendar","calendar"),("Pages","doc")])
ms = lambda t, d, ok: f'<span class="row" style="gap:5px;font-size:12px;color:{GREEN if ok else MUTED}">{i("flag",12,GREEN if ok else MUTED)}{t} · {d}</span>'
header = f'''<div style="padding:14px 16px 0;border-bottom:1px solid {LINE};display:flex;flex-direction:column;gap:10px">
<div class="row" style="gap:10px"><span style="width:30px;height:30px;border-radius:8px;background:color-mix(in srgb,{PURPLE} 25%,#262626);display:inline-flex;align-items:center;justify-content:center">{i("board",16,PURPLE)}</span>
<div style="flex:1"><div style="font-size:17px;font-weight:600">Site redesign</div><div style="font-size:12px;color:{MUTED}">Example Studio · client <a href="#">Example Print</a> · Nov 2 – Jan 15</div></div>
<span class="chip" style="background:color-mix(in srgb,{GREEN} 16%,#262626);color:{GREEN}">Active</span>
<div class="row" style="gap:0"><span class="av" style="background:{ACC_TEXT};border:2px solid {BG}">LM</span><span class="av" style="background:{BLUE};border:2px solid {BG};margin-left:-6px">HB</span><span class="av" style="background:{TEAL};border:2px solid {BG};margin-left:-6px">IR</span><span class="av" style="background:#e98bb5;border:2px solid {BG};margin-left:-6px">CM</span></div>
<button class="ic" aria-label="More">{i("more")}</button></div>
<div class="row" style="gap:16px"><div class="row" style="gap:8px;width:260px"><div style="flex:1;height:6px;border-radius:9px;background:{ACTIVE}"><div style="width:57%;height:6px;border-radius:9px;background:{ACC}"></div></div><span style="font-size:12px;color:{MUTED}">8 of 14</span></div>{ms("Wireframes","Nov 20",True)}{ms("Design sign-off","Dec 2",False)}{ms("Launch","Jan 15",False)}</div>
<div class="row" style="gap:2px">{views}<span style="flex:1"></span><span style="font-size:12px;color:{FAINT}">Group by Status</span></div></div>'''
center = f'<section style="flex:1;min-width:0;display:flex;flex-direction:column">{header}<div style="flex:1;min-height:0;display:flex;gap:12px;padding:14px 16px;overflow:hidden">{cols}</div></section>'
html = shell("Projects — Site redesign", "Projects", projside("site") + center, primary="New task")
open("project/Board.dc.html","w").write(html)
print(len(html))
