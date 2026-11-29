from lib import *
import cal2
from cal_more import field, boxed

# ---------- L3 Task opened from a calendar card ----------
def task_panel():
    sub = lambda done, t: f'<div class="row" style="height:28px;gap:8px">{i("boxck" if done else "box",14,FAINT if done else MUTED)}<span style="{"text-decoration:line-through;color:"+FAINT if done else ""}">{t}</span></div>'
    com = lambda who, when, t: f'<div style="display:flex;gap:9px;padding:6px 0">{ph(who,22)}<div style="flex:1"><div class="row" style="gap:6px"><span style="font-weight:530">{PEOPLE[who][0]}</span><span style="font-size:11px;color:{FAINT}">{when}</span></div><div style="color:{MUTED};font-size:12.5px">{t}</div></div></div>'
    return f'''<aside style="width:380px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column">
<div class="row" style="padding:12px 12px 6px;align-items:flex-start;gap:8px">{i("box",18,MUTED)}<div style="flex:1;min-width:0"><div style="font-size:16px;font-weight:600">Homepage wireframes</div><div style="font-size:12px;color:{MUTED}">Site redesign · task</div></div><button class="ic" aria-label="Open the project">{i("expand",14)}</button><button class="ic" aria-label="Close">{i("x")}</button></div>
<div style="padding:6px 14px 10px;display:flex;flex-direction:column;gap:4px">
{field("Status", status("In progress"))}
{field("Assignees", f'<span class="row" style="gap:5px">{ph("lea",20)}Léa Martin{ph("hugo",20)}Hugo Bernard</span><button class="ic" aria-label="Add an assignee" style="width:24px;height:24px;border-radius:999px;border:1px dashed {LINE2}">{i("plus",12,MUTED)}</button>')}
{field("When", boxed("Tue, Dec 1", icon="calendar") + boxed("Anytime") + boxed("2h"))}
{field("Repeat", f'<span style="color:{FAINT}">Never</span>')}
{field("Project", f'{i("table",13,MUTED)}Site redesign <span style="font-size:11px;color:{FAINT}">· 5725</span>')}
{field("Added by", f'{ph("hugo",18)}<span style="color:{MUTED}">Hugo Bernard · Nov 28</span><span title="The author and the assignees can edit" class="row" style="gap:4px;font-size:11px;color:{FAINT}">{i("users",12)}3 can edit</span>')}</div>
<div style="padding:8px 14px;border-top:1px solid {LINE}"><div class="row" style="height:26px"><span class="lbl" style="flex:1">Subtasks · 2 / 5</span>{i("plus",13,FAINT)}</div>
{sub(True,"Sitemap")}{sub(True,"Hero section")}{sub(False,"Services grid")}{sub(False,"Case studies")}{sub(False,"Contact block")}</div>
<div style="padding:8px 14px;border-top:1px solid {LINE};flex:1;display:flex;flex-direction:column"><div class="row" style="height:26px;gap:12px"><span style="font-weight:530">Comments 2</span><span style="color:{FAINT}">History</span></div>
{com("hugo","yesterday","Keep the hero short, Camille's copy arrives Friday.")}{com("lea","2 h ago","OK — grid of 6 services, I'll share a first version tonight.")}
<span style="flex:1"></span><div class="row" style="height:34px;padding:0 10px;border-radius:7px;background:{BG};border:1px solid {LINE2};color:{FAINT};gap:8px">{i("comment",13)}Comment, @ to mention</div></div>
</aside>'''

# ---------- L6 Insert menu and templates ----------
def insert_page():
    def item(ic, t, sub="", sel=False):
        return f'<div class="row" style="height:34px;padding:0 10px;border-radius:6px;gap:10px;{"background:"+ACTIVE+";" if sel else ""}"><span style="width:26px;height:26px;border-radius:6px;border:1px solid {LINE2};display:inline-flex;align-items:center;justify-content:center;background:{BG}">{i(ic,14,MUTED)}</span><span style="flex:1">{t}</span><span style="font-size:11px;color:{FAINT}">{sub}</span></div>'
    g = lambda t: f'<div class="lbl" style="padding:8px 12px 2px">{t}</div>'
    menu = f'''<div style="position:absolute;left:510px;top:300px;width:330px;border-radius:10px;background:{SURF};border:1px solid {LINE2};box-shadow:0 18px 48px rgba(0,0,0,.55);padding:4px;z-index:5">
{g("Text")}{item("h","Heading","#")}{item("boxck","Task","[ ]")}{item("toggle","Toggle",">")}{item("callout","Callout")}{item("board","Tabs")}
{g("Views")}{item("table","Table of a list","linked")}{item("calendar","Calendar view")}
{g("Files")}{item("upload","Upload a file","embed or link",True)}{item("cube","3D model",".glb .obj .fbx")}{item("link","Link to a page, task, contact…","@")}</div>'''
    tpl = lambda ic, t, sub: f'<div style="border-radius:8px;border:1px solid {LINE};background:{SURF};padding:12px;display:flex;flex-direction:column;gap:6px">{i(ic,18,MUTED)}<div style="font-weight:530">{t}</div><div style="font-size:11.5px;color:{FAINT};line-height:1.45">{sub}</div></div>'
    center = f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column;position:relative">
{page_head("doc","", f'{i("folder",13)}Clients<span>/</span>Example Hotels<span>/</span><span style="color:{TEXT}">Untitled</span>')}
<div style="flex:1;min-height:0;overflow:hidden;padding:40px 0 0"><div style="width:760px;margin:0 auto;display:flex;flex-direction:column;gap:12px">
<div style="font-size:30px;font-weight:650;color:{FAINT}">Untitled</div>
<div class="lbl" style="margin-top:6px">Start from a template</div>
<div style="display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:10px">{tpl("users","Meeting notes","Agenda, then minutes; lines become tasks")}{tpl("doc","Client brief","Goals, deliverables, files, contacts")}{tpl("board","Workflow","Tabs and toggles, step by step")}{tpl("table","Project","Properties, tasks, files, notes")}</div>
<div class="row" style="margin-top:14px;gap:8px;font-size:15px"><span style="color:{TEXT}">/</span><span style="width:1.5px;height:18px;background:{ACC_TEXT}"></span><span style="color:{FAINT}">Type to filter</span></div>
</div></div>{menu}</section>'''
    return center

# ---------- L7 Files in a folder ----------
def files_page():
    rows = [("doc","Brief v3.pdf","2.1 MB","Nov 28","lea","2 pages"),("sheet","Quote 5738.xlsx","48 KB","Nov 26","hugo","Project"),("doc","Contract.docx","92 KB","Nov 20","antoine",""),
            ("play","Rough cut v2.mp4","1.2 GB","Nov 30","maxime","Kick-off notes"),("image","Location scout 01.jpg","5.8 MB","Nov 18","noe",""),("cube","Lobby scan.glb","64 MB","Nov 19","noe","Workflows"),
            ("code","Landing page.html","24 KB","Nov 25","hugo",""),("folder","Rushes","312 files","Nov 30","maxime","")]
    cols = "minmax(0,1.6fr) 90px 90px 140px minmax(0,1fr)"
    body = ""
    for k, (ic, n, s, d, who, used) in enumerate(rows):
        sel = f"background:{ACC_SOFT};" if k == 5 else ""
        u = f'<span class="row" style="gap:5px;font-size:12px;color:{MUTED}">{i("link",12)}{used}</span>' if used else f'<span style="color:{FAINT};font-size:12px">—</span>'
        body += f'<div style="display:grid;grid-template-columns:{cols};gap:12px;align-items:center;height:38px;padding:0 20px;border-bottom:1px solid {LINE};{sel}"><span class="row" style="gap:9px;font-weight:530">{i(ic,15,MUTED)}{n}</span><span style="font-size:12px;color:{MUTED}">{s}</span><span style="font-size:12px;color:{MUTED}">{d}</span><span class="row" style="gap:6px">{ph(who,20)}<span style="font-size:12px;color:{MUTED}">{PEOPLE[who][0].split()[0]}</span></span>{u}</div>'
    head = "".join(f'<span>{t}</span>' for t in ["Name", "Size", "Modified", "By", "Used in"])
    right = f'<button class="btn" style="background:{RAISED}">{i("folder",13)}New folder</button><button class="btn" style="background:{ACC};color:#000">{i("upload",13,"#000")}Upload</button>'
    preview = f'''<aside style="width:320px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column">
<div style="height:220px;background:radial-gradient(circle at 50% 40%,#2d2d2d,#1a1a1a);display:flex;align-items:center;justify-content:center;position:relative"><svg width="150" height="124" viewBox="0 0 170 140"><g fill="none" stroke="#8a8a8a"><path d="M85 10 150 45 85 80 20 45Z" fill="#3a3a3a"/><path d="M20 45v50l65 35V80Z" fill="#2c2c2c"/><path d="M150 45v50l-65 35V80Z" fill="#333"/></g></svg><button class="ic" style="position:absolute;right:8px;top:8px" aria-label="Full screen">{i("expand",14)}</button></div>
<div style="padding:12px 14px;display:flex;flex-direction:column;gap:6px">
<div style="font-weight:600">Lobby scan.glb</div><div style="font-size:12px;color:{FAINT}">3D model · 64 MB · 412 k triangles</div>
<div class="row" style="gap:6px;margin-top:4px"><button class="btn" style="background:{RAISED}">{i("expand",13)}Open</button><button class="btn" style="background:{RAISED}">Open in Obview 3D</button><button class="ic" aria-label="More">{i("more")}</button></div>
<div style="height:1px;background:{LINE};margin:8px 0"></div>
<div class="row" style="gap:8px;font-size:12px;color:{MUTED}">{i("link",13)}Embedded in <a href="#">Workflows</a></div>
<div class="row" style="gap:8px;font-size:12px;color:{MUTED}">{i("clock",13)}3 versions · Nov 19</div>
<div class="row" style="gap:8px;font-size:12px;color:{MUTED};align-items:flex-start">{i("server",13)}<span>On the Example Studio server, in <span style="color:{TEXT}">Clients/Example Hotels/Brand film</span></span></div>
<div class="row" style="gap:8px;font-size:12px;color:{MUTED}">{i("lockopen",13)}Readable · like Example Hotels</div>
</div></aside>'''
    center = f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column">
{page_head("folder","", f'{i("folder",13)}Clients<span>/</span>Example Hotels<span>/</span><span style="color:{TEXT}">Brand film</span>')}
<div style="padding:22px 20px 12px;display:flex;flex-direction:column;gap:12px"><div class="row" style="gap:10px">{i("folder",22,MUTED)}<span style="font-size:26px;font-weight:650">Brand film</span></div>
{views([("list","List"),("image","Grid")], "List", right)}</div>
<div style="display:grid;grid-template-columns:{cols};gap:12px;height:32px;align-items:center;padding:0 20px;border-top:1px solid {LINE};border-bottom:1px solid {LINE};font-size:11.5px;color:{FAINT}">{head}</div>
{body}
<div style="margin:16px 20px;height:70px;border-radius:10px;border:1.5px dashed {LINE2};display:flex;align-items:center;justify-content:center;gap:8px;color:{FAINT}">{i("upload",15)}Drop files or folders here</div>
</section>'''
    return center + preview

# ---------- L8 Viewer window ----------
def viewer():
    thumbs = "".join(f'<div style="width:96px;height:64px;border-radius:6px;background:{c};border:{"2px solid "+ACC_TEXT if k==2 else "1px solid "+LINE};display:flex;align-items:center;justify-content:center;flex:none">{i(ic,18,MUTED)}</div>' for k, (ic, c) in enumerate([("doc","#2a2a2a"),("play","#2c2733"),("cube","#2d2d2d"),("image","#3a3026"),("code","#252a33")]))
    win = f'''<div style="position:absolute;left:90px;top:40px;width:1260px;height:820px;border-radius:12px;background:#151515;border:1px solid {LINE2};box-shadow:0 30px 80px rgba(0,0,0,.6);overflow:hidden;display:flex;flex-direction:column">
<div class="row" style="height:44px;padding:0 12px;background:#202020;border-bottom:1px solid {LINE};gap:10px">{i("cube",15,MUTED)}<span style="font-weight:600">Lobby scan.glb</span><span style="font-size:12px;color:{FAINT}">Clients / Example Hotels / Brand film · 3 of 8</span><span style="flex:1"></span>
<span class="row" style="gap:5px;font-size:11px;color:{FAINT}" title="3D shown by Obview 3D">{i("cube",12)}Obview 3D</span>{seg(["Shaded","Wireframe","Textured"],"Textured",11)}<button class="ic" aria-label="Reset view">{i("refresh",14)}</button><button class="btn" style="background:{RAISED}">Open in Obview 3D</button><button class="btn" style="background:{RAISED}">{i("link",13)}Embed in a page</button><button class="ic" aria-label="Close">{i("x")}</button></div>
<div style="flex:1;position:relative;background:radial-gradient(circle at 50% 45%,#2e2e2e,#151515)">
<svg style="position:absolute;left:50%;top:48%;transform:translate(-50%,-50%)" width="520" height="400" viewBox="0 0 170 140"><g stroke="#9a9a9a" stroke-width=".5"><path d="M85 10 150 45 85 80 20 45Z" fill="#45413b"/><path d="M20 45v50l65 35V80Z" fill="#34312c"/><path d="M150 45v50l-65 35V80Z" fill="#3d3934"/><path d="M60 60h25v25H60z" fill="#2a2724" transform="skewY(28) translate(0,-30)"/></g><g stroke="#666" stroke-width=".3"><path d="M52 27l65 35M118 27 53 62M41 33l65 35M129 33 64 68"/></g></svg>
<div style="position:absolute;left:16px;bottom:14px;font-size:11px;color:{FAINT}" class="row">{i("cube",12)}Drag to turn · Shift + drag to move · wheel to zoom</div>
<button class="ic" style="position:absolute;left:12px;top:50%;width:34px;height:34px;background:{RAISED}" aria-label="Previous">{i("chevL")}</button><button class="ic" style="position:absolute;right:12px;top:50%;width:34px;height:34px;background:{RAISED}" aria-label="Next">{i("chevR")}</button></div>
<div class="row" style="height:84px;padding:0 14px;gap:8px;background:#1b1b1b;border-top:1px solid {LINE};justify-content:center">{thumbs}</div></div>'''
    bg = f'<div style="position:absolute;inset:0;background:#141414"></div>'
    return HEAD.replace('{title}', 'Viewer') + f'<div style="width:100%;height:900px;position:relative;overflow:hidden;font-family:Geist,system-ui,sans-serif;font-size:13px;color:{TEXT};line-height:1.45">{bg}{win}</div>' + TAIL.format(h=900)

# ---------- L9 Settings › Library files ----------
def protect_seg(enc):
    return seg(["Readable", "Encrypted"], "Encrypted" if enc else "Readable", 12)

def settings_files():
    from app3 import settings_nav
    side = settings_nav("Library files")
    def sec(title, body, extra=""):
        return f'<div><div class="row" style="padding:6px 0 4px"><span style="font-weight:600;flex:1">{title}</span>{extra}</div><div style="border-radius:10px;background:{SURF};border:1px solid {LINE};overflow:hidden">{body}</div></div>'
    def frow(depth, icon, name, enc, sub="", inherited=False, last=False):
        b = "" if last else f"border-bottom:1px solid {LINE};"
        right = f'<span style="font-size:12px;color:{FAINT}">{"Encrypted" if enc else "Readable"} · from above</span>' if inherited else protect_seg(enc)
        from lib import ico
        s2 = f'<span style="font-size:11px;color:{FAINT}">{sub}</span>' if sub else ""
        return f'<div class="row" style="height:44px;padding:0 14px 0 {14+depth*20}px;gap:9px;{b}">{ico(icon,15)}<span style="flex:1">{name}</span>{s2}{right}</div>'
    tip = f'''<div style="position:absolute;left:28px;top:-10px;width:290px;padding:10px 12px;border-radius:8px;background:#2c2c2c;border:1px solid {LINE2};box-shadow:0 10px 30px rgba(0,0,0,.5);font-size:12px;line-height:1.5;z-index:3">
<div style="font-weight:600;margin-bottom:2px">Readable</div><div style="color:{MUTED}">Files stay ordinary files on the server: open them without Cleis. The server and its admins can read them.</div>
<div style="font-weight:600;margin:8px 0 2px">Encrypted</div><div style="color:{MUTED}">Only members with access read them, in Cleis or with the free cleis-files tool and the recovery key.</div></div>'''
    info = f'<span style="position:relative;display:inline-flex">{i("info",14,MUTED)}{tip}</span>'
    content = f'''<div style="flex:1;min-width:0;overflow:hidden;padding:20px 32px"><div style="max-width:760px;display:flex;flex-direction:column;gap:18px">
<div style="font-size:20px;font-weight:600">Library files</div>
{sec("Protection by folder",
  frow(0,"e:🗂️","Projects",False,"14 projects") + frow(0,"e:🧰","Workflows",False) + frow(0,"folder","Clients",False)
  + frow(1,"e:🏨","Example Hotels",False,"",True) + frow(1,"e:⚖️","Example Legal — contracts",True,"admin papers")
  + frow(0,"e:🧾","Billing",True) + frow(0,"e:🎥","Gear and tools",False,"",False,True), info)}
{sec("New folders", f'<div class="row" style="height:44px;padding:0 14px"><span style="flex:1">Protection of a new top folder</span>{protect_seg(False)}</div>')}
{sec("Server", f'<div class="row" style="min-height:44px;padding:0 14px"><span style="flex:1">Hide folder and file names on the server</span>{switch(False)}</div><div class="row" style="min-height:44px;padding:0 14px;border-top:1px solid {LINE}"><span style="flex:1">Versions kept per file</span>{boxed("10")}</div>')}
</div></div>'''
    return side + content

# ---------- New page: name, place, icon, template, protection ----------
def new_page():
    from lib import ico
    tpl = lambda e, t, sub, sel=False: f'<div style="border-radius:8px;border:1px solid {ACC if sel else LINE};background:{ACC_SOFT if sel else BG};padding:10px;display:flex;flex-direction:column;gap:4px">{ico(e,20)}<div style="font-weight:530">{t}</div><div style="font-size:11px;color:{FAINT};line-height:1.4">{sub}</div></div>'
    tip = f'<div style="position:absolute;left:118px;bottom:40px;width:300px;padding:9px 11px;border-radius:8px;background:#2c2c2c;border:1px solid {LINE2};box-shadow:0 10px 30px rgba(0,0,0,.5);font-size:12px;line-height:1.5;color:{MUTED};z-index:3"><b style="color:{TEXT}">Readable</b>: ordinary files on the server, open without Cleis. Choose <b style="color:{TEXT}">Encrypted</b> for contracts, pay slips, papers.</div>'
    inner = f'''<div style="padding:16px 18px 12px;display:flex;flex-direction:column;gap:12px">
<div class="row"><span style="font-weight:600;font-size:15px;flex:1">New page</span><button class="ic" aria-label="Close">{i("x")}</button></div>
<div class="row" style="gap:10px"><button class="ic" aria-label="Icon" style="width:40px;height:40px;border-radius:8px;border:1px solid {LINE2};font-size:22px;font-family:Noto Color Emoji,sans-serif">🏨</button><div class="row" style="flex:1;height:40px;padding:0 12px;border-radius:8px;background:{BG};border:1px solid {ACC};font-size:15px">Projects — Example Hotels<span style="width:1.5px;height:18px;background:{ACC_TEXT};margin-left:2px"></span></div></div>
{field("In", f'<span class="row" style="gap:6px">{i("folder",13,MUTED)}Clients<span style="color:{FAINT}">/</span>{ico("e:🏨",13)}Example Hotels</span>')}
<div class="lbl" style="margin-top:4px">Start from</div>
<div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px">
{tpl("doc","Blank page","Text, toggles, tabs, files")}{tpl("table","Project Table","Table of projects; each one gets its page",True)}{tpl("e:📁","Project page","Tasks, files, notes")}
{tpl("e:📣","Social media planning","Posts by date, network, state")}{tpl("users","Meeting notes","Agenda, then minutes")}{tpl("e:🧰","Workflow","Tabs and steps")}</div>
<div class="row" style="gap:10px;margin-top:4px;position:relative"><span style="width:92px;color:{MUTED};font-size:12px" class="row" title="Readable: ordinary files on the server, open without Cleis. Encrypted: for contracts, pay slips, papers.">Protection {i("info",13,MUTED)}</span>{seg(["Readable","Encrypted"],"Readable",12)}<span style="font-size:11px;color:{FAINT}">like Example Hotels</span></div>
</div>
<div class="row" style="height:50px;padding:0 18px;border-top:1px solid {LINE};gap:8px"><span style="flex:1"></span><button class="btn" style="background:{RAISED}">Cancel</button><button class="btn" style="background:{ACC};color:#000">Next: options</button></div>'''
    return scrim() + popover(inner, 330, 90, 620)

# ---------- Template options: a projects table without technical words ----------
def template_options():
    from lib import status, tag
    def col(on, name, kind, opts=""):
        return f'<div class="row" style="min-height:40px;padding:4px 12px 4px 6px;gap:9px;border-bottom:1px solid {LINE}">{i("grip",13,FAINT)}{check(on,"#d4d4d4")}<span style="flex:1;{"" if on else "color:"+MUTED}">{name}</span><span style="font-size:11px;color:{FAINT}">{kind}</span>{opts}</div>'
    choice = lambda items: "".join(f'<span style="display:inline-flex;height:20px;padding:0 7px;border-radius:5px;background:{RAISED};border:1px solid {LINE};font-size:11px;color:{MUTED};align-items:center;gap:5px">{"<span style=\"width:6px;height:6px;border-radius:9px;background:"+c+"\"></span>" if c else ""}{t}</span>' for t, c in items)
    view = lambda ic, t, on: f'<div class="row" style="height:36px;padding:0 12px;gap:9px;border-bottom:1px solid {LINE}">{i(ic,14,MUTED)}<span style="flex:1">{t}</span>{switch(on)}</div>'
    panel = f'''<aside style="width:420px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column;position:relative">{edge("left")}
<div class="row" style="padding:14px 14px 8px"><div style="flex:1"><div style="font-weight:600;font-size:15px">Project Table</div><div style="font-size:12px;color:{FAINT}">Template options · change them later in the table</div></div><button class="ic" aria-label="Close">{i("x")}</button></div>
<div style="flex:1;min-height:0;overflow:hidden;padding:4px 14px;display:flex;flex-direction:column;gap:12px">
<div><div class="lbl" style="padding:4px 0">Columns</div><div style="border-radius:8px;border:1px solid {LINE};overflow:hidden">
{col(True,"No.","number","")}{col(True,"Client","contact")}{col(True,"Type","choice",choice([("Project",None),("Tender",None)]))}
{col(True,"Status","choice",choice([("To do",MUTED),("In progress",BLUE),("Done",GREEN)]))}{col(True,"Billing","choice",choice([("To bill",ORANGE),("Billed",None)]))}
{col(True,"People","members")}{col(True,"Due","date")}{col(False,"Budget","amount")}
<div class="row" style="height:36px;padding:0 12px;gap:8px;color:{MUTED}">{i("plus",13)}Add a column</div></div></div>
<div><div class="lbl" style="padding:4px 0">Views</div><div style="border-radius:8px;border:1px solid {LINE};overflow:hidden">{view("table","All projects",True)}{view("users","By person",True)}{view("board","By status",False)}{view("calendar","Calendar",True)}</div></div>
<div><div class="lbl" style="padding:4px 0">Each project page holds</div><div class="row" style="gap:6px;flex-wrap:wrap">{"".join(f'<span class="row" style="gap:6px;height:28px;padding:0 10px;border-radius:7px;background:{ACC_SOFT if on else RAISED};border:1px solid {ACC if on else LINE};font-size:12px">{i(ic,13)}{t}</span>' for ic,t,on in (("box","Tasks",True),("doc","Files",True),("users","Meeting notes",True),("comment","Comments",False)))}</div></div>
</div>
<div class="row" style="height:50px;padding:0 14px;border-top:1px solid {LINE};gap:8px"><span style="flex:1"></span><button class="btn" style="background:{RAISED}">Back</button><button class="btn" style="background:{ACC};color:#000">Create the table</button></div></aside>'''
    from lib import projects
    return projects() + panel

# ---------- Right-click in the Library's sidebar: quick creation ----------
def lib_context():
    from lib import ico
    mi = lambda ic, t, k="", sub=False, hov=False: f'<div class="row" style="height:30px;padding:0 10px;border-radius:5px;gap:9px;{"background:"+ACTIVE+";" if hov else ""}">{ico(ic,14,MUTED)}<span style="flex:1">{t}</span><span style="font-size:11px;color:{FAINT}">{k}</span>{i("chevR",11,FAINT) if sub else ""}</div>'
    sep = f'<div style="height:1px;background:{LINE};margin:4px 6px"></div>'
    menu = f'''<div style="position:absolute;left:150px;top:418px;width:240px;border-radius:9px;background:{SURF};border:1px solid {LINE2};box-shadow:0 14px 40px rgba(0,0,0,.55);padding:4px;z-index:6">
{mi("doc","New page","Ctrl N")}{mi("table","New Project Table")}{mi("folder","New folder")}{mi("e:📄","From a template","",True,True)}{mi("upload","Upload files…")}{sep}{mi("smile","Change icon…")}{mi("pen","Rename","F2")}{mi("lock","Protection","",True)}{sep}{mi("x","Move to trash","Del")}</div>'''
    sub = f'''<div style="position:absolute;left:394px;top:500px;width:220px;border-radius:9px;background:{SURF};border:1px solid {LINE2};box-shadow:0 14px 40px rgba(0,0,0,.55);padding:4px;z-index:6">
{mi("users","Meeting notes")}{mi("e:📁","Project page")}{mi("e:📣","Social media planning")}{mi("e:🧰","Workflow")}{sep}{mi("gear","Manage templates…")}</div>'''
    return menu + sub

# ---------- Side panels: closed sidebar, right panel resized ----------
def panels():
    fp = files_page()
    fp = fp.replace('<aside style="width:320px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column">'.replace("{LINE}", LINE).replace("{SURF}", SURF),
                    f'<aside style="width:420px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column;position:relative">{edge("left", True)}<div style="position:absolute;left:-58px;top:12px;z-index:4;padding:3px 7px;border-radius:5px;background:#2c2c2c;border:1px solid {LINE2};font-size:11px;color:{MUTED}">420 px</div>')
    return fp

if __name__ == "__main__":
    cards = dict(cal2.CARDS)
    cards[1] = [cal2.CARDS[1][0], card("Homepage wireframes", "2h · Site redesign", ACC_TEXT, ("lea",), sel=True), cal2.CARDS[1][2]]
    write("Lib-Task", shell2("Calendar — task", "Calendar", cal2.sidebar() + cal2.center(cal2.week_grid(cards), title="Nov 30 – Dec 4") + task_panel()))
    write("Lib-Insert", shell2("Library — new page", "Library", lib_side("hotels") + insert_page(), primary="New page"))
    write("Lib-Files", shell2("Library — files", "Library", lib_side("hotels") + files_page(), primary="New page"))
    open("project/Lib-Viewer.dc.html", "w").write(viewer())
    write("Settings-Files", shell2("Settings — Library files", "Settings", settings_files(), primary=None))
    write("Lib-New", shell2("Library — new page", "Library", lib_side("hotels") + files_page() + new_page(), primary="New page"))
    write("Lib-Templates", shell2("Library — template options", "Library", template_options(), primary="New page"))
    write("Lib-Context", shell2("Library — right-click in the sidebar", "Library", lib_side("hotels").replace('Example Hotels</span>', 'Example Hotels</span>', 1) + files_page() + lib_context(), primary="New page"))
    write("Panels", shell2("Library — side panels", "Library", panels(), primary="New page"))
