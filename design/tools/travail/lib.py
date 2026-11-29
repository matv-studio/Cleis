from kit2 import *

def ico(icon, size=14, color=None):
    if icon.startswith("e:"):
        return f'<span style="font-size:{size-1}px;line-height:1;width:{size}px;display:inline-flex;justify-content:center;font-family:Noto Color Emoji,Apple Color Emoji,Segoe UI Emoji,sans-serif">{icon[2:]}</span>'
    return i(icon, size, color) if color else i(icon, size)

def node(depth, icon, t, active=False, open_=None, n=None, muted=False):
    bg = f"background:{ACC_SOFT};color:{ACC_TEXT};" if active else ""
    car = (i("chevD", 11, FAINT) if open_ else i("chevR", 11, FAINT)) if open_ is not None else '<span style="width:11px;flex:none"></span>'
    col = f"color:{MUTED};" if muted and not active else ""
    cnt = f'<span style="font-size:11px;color:{FAINT}">{n}</span>' if n is not None else ""
    return f'<div class="row" style="height:28px;padding:0 8px 0 {6+depth*14}px;border-radius:6px;gap:6px;{bg}{col}">{car}{ico(icon)}<span style="flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">{t}</span>{cnt}</div>'

def lib_side(active="projects"):
    a = lambda k: active == k
    return f'''<aside style="width:248px;flex:none;border-right:1px solid {LINE};background:{SURF};padding:10px 8px;display:flex;flex-direction:column;gap:1px;overflow:hidden;position:relative">{edge("right")}
<div class="row" style="height:30px;padding:0 9px;border-radius:7px;background:{BG};border:1px solid {LINE2};color:{FAINT};margin-bottom:6px">{i("search",13)}<span style="flex:1">Search</span><span style="font-size:11px">Ctrl K</span></div>
{lbl("Favorites")}
{node(0,"table","Projects",a("projects"))}{node(0,"e:📣","Social media planning",a("edito"))}
{lbl("Example Studio")}
{node(0,"table","Projects",False,False,14)}
{node(0,"e:🧰","Workflows",a("wiki"),True)}{node(1,"doc","Colmap tracking",False,None,None,True)}{node(1,"e:🎨","Colour grading",False,None,None,True)}
{node(0,"folder","Clients",a("files"),True)}{node(1,"e:🏨","Example Hotels",a("hotels"),False)}{node(1,"folder","Example Print",False,False)}
{node(0,"e:🎥","Gear and tools")}
{lbl("Strategy")}
{node(0,"e:🧠","Projects — Strategy",False,None,19)}{node(0,"e:🧾","Billing")}{node(0,"e:📣","Social media planning",False)}
{lbl("Private")}
{node(0,"doc","Notes",False,False)}{node(0,"doc","Reading list")}
<span style="flex:1"></span>
<div style="border-top:1px solid {LINE};margin:0 -8px;padding:6px 8px 0">{node(0,"doc","Templates")}{node(0,"x","Trash")}</div>
</aside>'''

def status(t):
    c = {"In progress": BLUE, "To do": MUTED, "Stand-by": PURPLE, "Done": GREEN, "Published": GREEN, "Scheduled": ORANGE, "Draft": MUTED}[t]
    return f'<span class="row" style="gap:6px;font-size:12px"><span style="width:7px;height:7px;border-radius:9px;background:{c}"></span>{t}</span>'

def tag(t):
    return f'<span style="display:inline-flex;align-items:center;height:20px;padding:0 7px;border-radius:5px;background:{RAISED};border:1px solid {LINE};font-size:11.5px;color:{MUTED};white-space:nowrap">{t}</span>'

def views(items, active, right=""):
    v = ""
    for ic, t in items:
        on = t == active
        st = f"color:{TEXT};background:{RAISED};" if on else f"color:{MUTED};"
        v += f'<span class="row" style="gap:6px;height:28px;padding:0 10px;border-radius:6px;font-weight:530;{st}">{i(ic,13)}{t}</span>'
    return f'<div class="row" style="gap:2px">{v}<span style="flex:1"></span>{right}</div>'

def page_head(icon, title, crumbs, right=""):
    return f'''<div class="row" style="height:40px;padding:0 20px 0 8px;border-bottom:1px solid {LINE};color:{MUTED};font-size:12px;gap:6px;flex:none">{panel_btn("L", "Show or hide the sidebar")}{crumbs}<span style="flex:1"></span>{right}</div>'''

# ---------- L1 Projects table ----------
def projects():
    rows = [
     ("5725","Example Print","Project","Site redesign","In progress","Not billable",("lea","hugo"),"Jan 15","8/14"),
     ("5738","Example Hotels","Project","Brand film","In progress","To bill",("hugo","maxime"),"Dec 18","5/9"),
     ("5750","Example Hotels","Project","Social campaign — winter","In progress","Not billable",("julie","lea"),"Dec 22","2/6"),
     ("5749","Example Bakery","Tender","New shop opening","To do","Not billable",("ines",),"Jan 8","0/3"),
     ("5702","Example Legal","Project","Annual report 2026","In progress","To bill",("ines","julie"),"Dec 11","6/7"),
     ("5649","Example Print","Project","Catalogue spring","Stand-by","Not billable",("hugo",),"—","1/8"),
     ("5534","Example Hotels","Project","Recruitment videos","Done","Billed",("noe","maxime"),"Nov 20","9/9"),
     ("5511","Example Legal","Project","Employer brand","In progress","Not billable",("julie",),"Feb 2","3/10"),
     ("5428","Example Bakery","Project","Packaging","To do","Not billable",("ines","hugo"),"Mar 1","0/5"),
    ]
    cols = "70px 140px 90px minmax(0,1.6fr) 120px 110px 100px 80px 70px"
    head = "".join(f'<span class="row" style="gap:6px">{i(ic,12)}{t}</span>' for ic, t in [("hash","No."),("user","Client"),("tag","Type"),("doc","Project"),("dot","Status"),("tag","Billing"),("users","People"),("calendar","Due"),("check","Tasks")])
    body = ""
    for k, (no, cl, ty, pr, st, bi, ppl, due, tk) in enumerate(rows):
        sel = f"background:{ACC_SOFT};" if k == 0 else ""
        bil = f'<span style="font-size:12px;color:{ORANGE if bi=="To bill" else (MUTED if bi=="Billed" else FAINT)}">{bi}</span>'
        body += f'''<div style="display:grid;grid-template-columns:{cols};align-items:center;gap:10px;height:38px;padding:0 20px;border-bottom:1px solid {LINE};{sel}"><span style="color:{FAINT};font-variant-numeric:tabular-nums">{no}</span><span>{tag(cl)}</span><span style="color:{MUTED};font-size:12px">{ty}</span><span class="row" style="gap:7px;font-weight:530;min-width:0">{i("doc",13,MUTED)}<span style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{pr}</span></span>{status(st)}{bil}{phs(ppl,20)}<span style="color:{MUTED};font-size:12px">{due}</span><span style="color:{FAINT};font-size:12px">{tk}</span></div>'''
    right = f'<span class="row" style="gap:4px">{"".join(f"<button class=ic aria-label={a}>{i(ic,14)}</button>" for ic, a in (("filter","Filter"),("search","Search"),("gear","Options")))}</span><button class="btn" style="background:{ACC};color:#000;margin-left:6px">{i("plus",13,"#000")}New</button>'
    center = f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column">
{page_head("table","Projects", f'{i("folder",13)}Example Studio<span>/</span><span style="color:{TEXT}">Projects</span>', f'{phs(("lea","hugo","ines"),20)}<button class="ic" aria-label="Share">{i("users")}</button>')}
<div style="padding:22px 20px 10px;display:flex;flex-direction:column;gap:12px">
<div class="row" style="gap:10px">{i("table",22,MUTED)}<span style="font-size:26px;font-weight:650">Projects</span></div>
{views([("table","All projects"),("users","By person"),("board","By status"),("calendar","Calendar")], "All projects", right)}</div>
<div style="display:grid;grid-template-columns:{cols};gap:10px;height:32px;align-items:center;padding:0 20px;border-top:1px solid {LINE};border-bottom:1px solid {LINE};font-size:11.5px;color:{FAINT}">{head}</div>
{body}
<div class="row" style="height:36px;padding:0 20px;color:{FAINT};gap:6px">{i("plus",13)}New project<span style="flex:1"></span><span style="font-size:11px">9 projects · 2 to bill</span></div>
</section>'''
    return center

# ---------- L2 Project page ----------
def project_page():
    def prop(ic, k, v):
        return f'<div class="row" style="height:30px;gap:0"><span class="row" style="width:120px;color:{MUTED};gap:7px;font-size:12px">{i(ic,13)}{k}</span><span class="row" style="gap:6px">{v}</span></div>'
    def trow(done, t, who, when, dur):
        tt = f"text-decoration:line-through;color:{FAINT}" if done else ""
        return f'<div style="display:grid;grid-template-columns:20px minmax(0,1fr) 150px 110px 50px;align-items:center;gap:10px;height:36px;padding:0 6px;border-bottom:1px solid {LINE}">{i("boxck" if done else "box",15,FAINT if done else MUTED)}<span style="{tt}">{t}</span><span class="row" style="gap:7px">{ph(who,20)}<span style="font-size:12px;color:{MUTED}">{PEOPLE[who][0]}</span></span><span style="font-size:12px;color:{MUTED}" class="row">{i("calendar",12)}{when}</span><span style="font-size:12px;color:{FAINT};text-align:right">{dur}</span></div>'
    def fcard(ic, name, meta, thumb):
        return f'<div style="border-radius:8px;border:1px solid {LINE};background:{SURF};overflow:hidden"><div style="height:84px;background:{thumb};display:flex;align-items:center;justify-content:center">{i(ic,26,MUTED)}</div><div style="padding:7px 9px"><div style="font-size:12px;font-weight:530;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{name}</div><div style="font-size:11px;color:{FAINT}">{meta}</div></div></div>'
    center = f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column">
{page_head("doc","", f'{i("table",13)}Projects<span>/</span><span style="color:{TEXT}">Site redesign</span>', f'<span style="color:{FAINT}">Edited 5 min ago</span>{phs(("hugo",),20)}<button class="ic" aria-label="More">{i("more")}</button>')}
<div style="flex:1;min-height:0;overflow:hidden;padding:26px 0 0"><div style="width:860px;margin:0 auto;display:flex;flex-direction:column;gap:10px">
<div class="row" style="gap:10px"><span style="font-size:13px;color:{FAINT}">5725</span></div>
<div style="font-size:28px;font-weight:650;margin-top:-6px">Site redesign</div>
<div style="display:grid;grid-template-columns:1fr 1fr;column-gap:30px;padding-bottom:10px;border-bottom:1px solid {LINE}">
{prop("user","Client", f'{ph("camille",20)}Example Print <span style="color:{FAINT};font-size:12px">· Camille Martin</span>')}{prop("dot","Status", status("In progress"))}
{prop("users","People", phs(("lea","hugo","ines"),20))}{prop("tag","Billing", f'<span style="color:{FAINT}">Not billable</span>')}
{prop("calendar","Dates", f'<span>Nov 2 → Jan 15</span>')}{prop("flag","Next milestone", f'Design sign-off <span style="color:{FAINT};font-size:12px">· Wed</span>')}</div>
<div class="row" style="margin-top:8px"><span style="font-size:16px;font-weight:600;flex:1">Tasks</span><span style="font-size:12px;color:{FAINT}">8 of 14 done · shown in the calendar</span><button class="ic" aria-label="Add a task">{i("plus",14)}</button></div>
<div>{trow(False,"Homepage wireframes","lea","Today","2h")}{trow(False,"Navigation and footer","hugo","Thu, Dec 3","3h")}{trow(False,"Copy for the homepage","lea","Fri, Dec 4","3h")}{trow(False,"Design tokens","ines","Tue, Dec 8","4h")}{trow(True,"Brand guidelines","lea","Mon, Nov 30","2h")}</div>
<div class="row" style="margin-top:12px"><span style="font-size:16px;font-weight:600;flex:1">Files</span><span style="font-size:12px;color:{FAINT}">Clients / Example Print / Site redesign</span><button class="ic" aria-label="Upload">{i("upload",14)}</button></div>
<div style="display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:10px">
{fcard("doc","Brief v3.pdf","PDF · 2.1 MB","linear-gradient(160deg,#2b2b2b,#232323)")}{fcard("sheet","Quote 5725.xlsx","Excel · 48 KB","linear-gradient(160deg,#26302a,#222)")}{fcard("image","Moodboard.png","Image · 6.4 MB","linear-gradient(160deg,#3a3026,#26231f)")}{fcard("doc","Copy deck.docx","Word · 92 KB","linear-gradient(160deg,#252a33,#222)")}{fcard("play","Teaser.mp4","Video · 84 MB","linear-gradient(160deg,#2c2733,#222)")}</div>
<div class="row" style="margin-top:12px"><span style="font-size:16px;font-weight:600;flex:1">Notes</span></div>
<div class="row" style="gap:10px;height:32px">{i("doc",14,MUTED)}<span>Kick-off — notes</span><span style="font-size:12px;color:{FAINT}">Meeting · Mon, Nov 30</span></div>
<div class="row" style="gap:10px;height:32px">{i("doc",14,MUTED)}<span>Wireframe brief</span><span style="font-size:12px;color:{FAINT}">Page</span></div>
</div></div></section>'''
    return center

# ---------- L4 Wiki page ----------
def wiki():
    tabs = "".join(f'<span style="height:28px;display:inline-flex;align-items:center;padding:0 10px;border-radius:6px;font-weight:530;{"background:"+RAISED+";color:"+TEXT if k==0 else "color:"+MUTED}">{t}</span>' for k, t in enumerate(["Colmap tracking","Corridor key","ComfyUI"]))
    tog = lambda open_, t, body="": f'<div class="row" style="gap:8px;min-height:30px;font-weight:600">{i("chevD" if open_ else "chevR",13,MUTED)}{t}</div>{body}'
    step = lambda t: f'<div style="padding:3px 0 3px 14px;border-left:2px solid {LINE2};margin-left:21px">{t}</div>'
    code = lambda t: f'<span style="font-family:Geist Mono,monospace;font-size:12px;padding:1px 5px;border-radius:4px;background:{RAISED};color:{ACC_TEXT}">{t}</span>'
    pdf = f'''<div style="margin:6px 0 6px 21px;border-radius:8px;border:1px solid {LINE};background:{SURF};overflow:hidden;width:560px"><div class="row" style="height:34px;padding:0 10px;border-bottom:1px solid {LINE};gap:8px;font-size:12px">{i("doc",13,MUTED)}<span style="flex:1">Colmap settings cheat sheet.pdf</span><span style="color:{FAINT}">page 1 / 3</span><button class="ic" aria-label="Full screen">{i("expand",13)}</button></div>
<div style="height:150px;background:#2a2a2a;display:flex;gap:12px;padding:14px;box-sizing:border-box"><div style="flex:1;background:#ededed;border-radius:3px;padding:10px;display:flex;flex-direction:column;gap:6px">{''.join(f'<div style="height:6px;width:{w}%;background:#c8c8c8;border-radius:2px"></div>' for w in (70,90,85,60,95,40,80))}</div><div style="flex:1;background:#ededed;border-radius:3px;opacity:.7"></div></div></div>'''
    model = f'''<div style="margin:6px 0 0 21px;border-radius:8px;border:1px solid {LINE};overflow:hidden;width:560px;background:radial-gradient(circle at 50% 40%,#2d2d2d,#1c1c1c)"><div style="height:170px;position:relative;display:flex;align-items:center;justify-content:center">
<svg width="170" height="140" viewBox="0 0 170 140"><g fill="none" stroke="#8a8a8a" stroke-width="1"><path d="M85 10 150 45 85 80 20 45Z" fill="#3a3a3a"/><path d="M20 45v50l65 35V80Z" fill="#2c2c2c"/><path d="M150 45v50l-65 35V80Z" fill="#333"/><path d="M52 27l65 35M118 27 53 62M85 80v50" stroke="#555"/></g></svg>
<span class="row" style="position:absolute;left:10px;bottom:8px;font-size:11px;color:{FAINT};gap:5px">{i("cube",12)}scan_room.glb · drag to turn</span><button class="ic" style="position:absolute;right:6px;top:6px" aria-label="Full screen">{i("expand",13)}</button></div></div>'''
    grid = "".join(f'<span style="width:34px;height:34px;border-radius:7px;display:inline-flex;align-items:center;justify-content:center;font-size:22px;font-family:Noto Color Emoji,sans-serif;{"background:"+ACTIVE if e=="🧰" else ""}">{e}</span>' for e in ["🧰","🛠️","🎬","🎥","🎨","📣","🧠","🧾","📁","📊","📅","✅","🏨","🖨️","⚖️","🥐","🚀","💡","📌","🔒","📝","🎧","📦","🌐"])
    icons = "".join(f'<span style="width:34px;height:34px;border-radius:7px;display:inline-flex;align-items:center;justify-content:center">{i(n,17,MUTED)}</span>' for n in ("doc","table","folder","calendar","users","key","board","flag"))
    picker = f'''<div style="position:absolute;left:209px;top:100px;width:330px;border-radius:10px;background:{SURF};border:1px solid {LINE2};box-shadow:0 18px 48px rgba(0,0,0,.55);z-index:5;padding:10px;display:flex;flex-direction:column;gap:8px">
<div class="row" style="gap:2px">{seg(["Emoji","Cleis icons","Image"],"Emoji",12)}<span style="flex:1"></span><a href="#" style="font-size:12px">Remove</a></div>
<div class="row" style="height:30px;padding:0 9px;border-radius:7px;background:{BG};border:1px solid {LINE2};color:{FAINT}">{i("search",13)}Search</div>
<div class="lbl">Recent</div><div style="display:flex;flex-wrap:wrap;gap:2px">{grid}</div>
<div class="lbl">Cleis icons</div><div style="display:flex;flex-wrap:wrap;gap:2px">{icons}</div></div>'''
    center = f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column;position:relative">{picker}
{page_head("doc","", f'{i("folder",13)}Example Studio<span>/</span><span style="color:{TEXT}">Workflows</span>', f'<span style="color:{FAINT}">Edited May 4</span>{phs(("noe","maxime"),20)}<button class="ic" aria-label="Share">{i("users")}</button>')}
<div style="flex:1;min-height:0;overflow:hidden;padding:28px 0 0"><div style="width:760px;margin:0 auto;display:flex;flex-direction:column;gap:10px;line-height:1.6">
<div style="position:relative;width:56px;height:56px;border-radius:10px;display:flex;align-items:center;justify-content:center;background:{ACTIVE};outline:1px solid {LINE2}"><span style="font-size:40px;line-height:1;font-family:Noto Color Emoji,sans-serif">🧰</span></div>
<div style="font-size:30px;font-weight:650">Workflows</div>
<div class="row" style="gap:10px;padding:10px 14px;border-radius:8px;background:{SURF};border:1px solid {LINE};border-left:3px solid {ACC_TEXT}">{i("callout",15,ACC_TEXT)}<span>Hub of our workflows. Add one with a new tab, or duplicate an existing one.</span></div>
<div style="border-radius:10px;border:1px solid {LINE};padding:10px 14px 14px;display:flex;flex-direction:column;gap:8px">
<div class="row" style="gap:2px">{tabs}<span style="flex:1"></span>{i("plus",13,FAINT)}</div>
{tog(False,"What Colmap is for")}
{tog(False,"Install and links")}
{tog(True,"Run Colmap and import into Blender", step(f"Put the renamed videos in {code('02 VIDEOS')}") + step(f"Run the script in {code('05 SCRIPT')}") + step(f"In Blender: File › Import › Colmap (model / workspace), tick {code('Suppress Distortion Warnings')}") + pdf + model)}
{tog(False,"Set up the scene in Blender")}
</div></div></div></section>'''
    return center

# ---------- L5 Table page with long text ----------
def edito():
    cols = "90px minmax(0,1fr) 110px 96px 90px minmax(0,2.2fr) 100px"
    head = "".join(f'<span class="row" style="gap:6px">{i(ic,12)}{t}</span>' for ic, t in [("calendar","Date"),("doc","Subject"),("user","Person"),("tag","Network"),("tag","Format"),("doc","Text"),("dot","State")])
    rows = [
     ("Jan 15","Culture post","julie","Instagram","Carousel","Between the Winter Games, the elections and the World Cup, culture stays at the heart of what we do. All year we will share a few cultural picks — here are ours for January and February.","Published"),
     ("Jan 15","Culture post","julie","LinkedIn","Carousel","Culture stays at the heart of our work. All year long we will suggest a few exciting cultural picks — starting with January and February.","Published"),
     ("Jan 29","New year film","julie","LinkedIn","Video","","Scheduled"),
     ("Jan 29","New year film","julie","Instagram","Reel","","Scheduled"),
     ("Jan 13","Call for video makers","noe","Instagram","Story","Calling all talents: we are looking for social media video partners. Mobile-first, sharp on hooks and rhythm? Details and application: example-studio.com/jobs","Scheduled"),
     ("Feb 3","Behind the scenes — shoot","noe","Instagram","Reel","","Draft"),
    ]
    body = ""
    for d, s, who, net, fmt, txt, st in rows:
        t = f'<span style="display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;color:{MUTED};font-size:12px;line-height:1.5">{txt}</span>' if txt else f'<span style="color:{FAINT};font-size:12px">—</span>'
        body += f'<div style="display:grid;grid-template-columns:{cols};gap:12px;align-items:center;min-height:40px;padding:8px 20px;border-bottom:1px solid {LINE};box-sizing:border-box"><span style="color:{MUTED};font-size:12px">{d}</span><span style="font-weight:530">{s}</span><span class="row" style="gap:6px">{ph(who,20)}<span style="font-size:12px">{PEOPLE[who][0].split()[0]}</span></span><span>{tag(net)}</span><span>{tag(fmt)}</span>{t}{status(st)}</div>'
    right = f'<span class="row" style="gap:5px;font-size:12px;color:{FAINT}">{i("lock",12)}Locked</span><span class="row" style="gap:4px">{"".join(f"<button class=ic aria-label={a}>{i(ic,14)}</button>" for ic, a in (("filter","Filter"),("search","Search"),("expand","Full width")))}</span><button class="btn" style="background:{ACC};color:#000;margin-left:6px">{i("plus",13,"#000")}New</button>'
    return f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column">
{page_head("table","", f'{i("folder",13)}Strategy<span>/</span><span style="color:{TEXT}">Social media planning</span>', f'{phs(("julie","noe"),20)}')}
<div style="padding:22px 20px 10px;display:flex;flex-direction:column;gap:12px">
<div style="font-size:26px;font-weight:650">Social media planning</div>
<div class="row" style="gap:8px;color:{MUTED}">{i("chevR",13)}<span>Valentine's day video</span><span style="font-size:11px;color:{FAINT}">brief</span></div>
<div style="font-size:17px;font-weight:600;margin-top:6px">January</div>
{views([("table","This year"),("table","2026"),("calendar","Calendar")], "This year", right)}</div>
<div style="display:grid;grid-template-columns:{cols};gap:12px;height:32px;align-items:center;padding:0 20px;border-top:1px solid {LINE};border-bottom:1px solid {LINE};font-size:11.5px;color:{FAINT}">{head}</div>
{body}
<div class="row" style="height:36px;padding:0 20px;color:{FAINT};gap:6px">{i("plus",13)}New post<span style="flex:1"></span><span style="font-size:11px">Long text: two lines here, all of it when the row opens</span></div>
</section>'''

if __name__ == "__main__":
    write("Lib-Projects", shell2("Library — Projects", "Library", lib_side("projects") + projects(), primary="New page"))
    write("Lib-Project", shell2("Library — Site redesign", "Library", lib_side("projects") + project_page(), primary="New page"))
    write("Lib-Wiki", shell2("Library — Workflows", "Library", lib_side("wiki") + wiki(), primary="New page"))
    write("Lib-Table", shell2("Library — Social media planning", "Library", lib_side("edito") + edito(), primary="New page"))
