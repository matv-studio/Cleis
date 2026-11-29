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
{field("Assignee", f'{ph("lea",20)}Léa Martin')}
{field("When", boxed("Tue, Dec 1", icon="calendar") + boxed("Anytime") + boxed("2h"))}
{field("Repeat", f'<span style="color:{FAINT}">Never</span>')}
{field("Project", f'{i("table",13,MUTED)}Site redesign <span style="font-size:11px;color:{FAINT}">· 5725</span>')}
{field("Added by", f'{ph("hugo",18)}<span style="color:{MUTED}">Hugo Bernard · Nov 28</span>')}</div>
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
<div class="row" style="gap:6px;margin-top:4px"><button class="btn" style="background:{RAISED}">{i("expand",13)}Open</button><button class="btn" style="background:{RAISED}">Open with…</button><button class="ic" aria-label="More">{i("more")}</button></div>
<div style="height:1px;background:{LINE};margin:8px 0"></div>
<div class="row" style="gap:8px;font-size:12px;color:{MUTED}">{i("link",13)}Embedded in <a href="#">Workflows</a></div>
<div class="row" style="gap:8px;font-size:12px;color:{MUTED}">{i("clock",13)}3 versions · Nov 19</div>
<div class="row" style="gap:8px;font-size:12px;color:{MUTED};align-items:flex-start">{i("server",13)}<span>On the Example Studio server, in <span style="color:{TEXT}">Clients/Example Hotels/Brand film</span></span></div>
<div class="row" style="gap:8px;font-size:12px;color:{MUTED}">{i("drive",13)}Readable copy on this computer</div>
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
{seg(["Shaded","Wireframe","Textured"],"Textured",11)}<button class="ic" aria-label="Reset view">{i("refresh",14)}</button><button class="btn" style="background:{RAISED}">Open with…</button><button class="btn" style="background:{RAISED}">{i("link",13)}Embed in a page</button><button class="ic" aria-label="Close">{i("x")}</button></div>
<div style="flex:1;position:relative;background:radial-gradient(circle at 50% 45%,#2e2e2e,#151515)">
<svg style="position:absolute;left:50%;top:48%;transform:translate(-50%,-50%)" width="520" height="400" viewBox="0 0 170 140"><g stroke="#9a9a9a" stroke-width=".5"><path d="M85 10 150 45 85 80 20 45Z" fill="#45413b"/><path d="M20 45v50l65 35V80Z" fill="#34312c"/><path d="M150 45v50l-65 35V80Z" fill="#3d3934"/><path d="M60 60h25v25H60z" fill="#2a2724" transform="skewY(28) translate(0,-30)"/></g><g stroke="#666" stroke-width=".3"><path d="M52 27l65 35M118 27 53 62M41 33l65 35M129 33 64 68"/></g></svg>
<div style="position:absolute;left:16px;bottom:14px;font-size:11px;color:{FAINT}" class="row">{i("cube",12)}Drag to turn · Shift + drag to move · wheel to zoom</div>
<button class="ic" style="position:absolute;left:12px;top:50%;width:34px;height:34px;background:{RAISED}" aria-label="Previous">{i("chevL")}</button><button class="ic" style="position:absolute;right:12px;top:50%;width:34px;height:34px;background:{RAISED}" aria-label="Next">{i("chevR")}</button></div>
<div class="row" style="height:84px;padding:0 14px;gap:8px;background:#1b1b1b;border-top:1px solid {LINE};justify-content:center">{thumbs}</div></div>'''
    bg = f'<div style="position:absolute;inset:0;background:#141414"></div>'
    return HEAD.replace('{title}', 'Viewer') + f'<div style="width:100%;height:900px;position:relative;overflow:hidden;font-family:Geist,system-ui,sans-serif;font-size:13px;color:{TEXT};line-height:1.45">{bg}{win}</div>' + TAIL.format(h=900)

# ---------- L9 Settings › Library files ----------
def settings_files():
    from cal_more import settings_cal
    side = settings_cal().split('<div style="flex:1;min-width:0;overflow:hidden;padding:20px 32px">')[0].replace(f'background:{ACC_SOFT};color:{ACC_TEXT};">Calendar', '">Calendar').replace('">Library files', f'background:{ACC_SOFT};color:{ACC_TEXT};">Library files')
    def sec(title, body, sub=""):
        s = f'<div style="font-size:12px;color:{FAINT};padding:0 0 8px">{sub}</div>' if sub else ""
        return f'<div><div style="font-weight:600;padding:6px 0 4px">{title}</div>{s}<div style="border-radius:10px;background:{SURF};border:1px solid {LINE};overflow:hidden">{body}</div></div>'
    def opt(on, t, sub, note, tone=MUTED):
        dot = f'<span style="width:14px;height:14px;border-radius:9px;border:1.5px solid {ACC_TEXT if on else LINE2};display:inline-flex;align-items:center;justify-content:center;flex:none;margin-top:2px">{"<span style=\"width:6px;height:6px;border-radius:9px;background:"+ACC_TEXT+"\"></span>" if on else ""}</span>'
        return f'<div class="row" style="align-items:flex-start;gap:12px;padding:12px 14px;border-bottom:1px solid {LINE};{"background:"+ACC_SOFT+";" if on else ""}">{dot}<div style="flex:1"><div style="font-weight:530">{t}</div><div style="font-size:12px;color:{MUTED}">{sub}</div></div><span style="font-size:11px;color:{tone};max-width:200px;text-align:right">{note}</span></div>'
    def where(ic, space, place, n):
        return f'<div class="row" style="min-height:46px;padding:0 14px;border-bottom:1px solid {LINE};gap:10px"><span style="flex:1;font-weight:530">{space}</span><span class="row" style="gap:7px;color:{MUTED}">{i(ic,14)}{place}</span><span style="font-size:11px;color:{FAINT};width:70px;text-align:right">{n}</span>{i("chev",12,FAINT)}</div>'
    tree = lambda d, t, enc: f'<div class="row" style="height:24px;padding-left:{d*16}px;gap:7px;font-family:Geist Mono,monospace;font-size:12px">{i("folder",13,MUTED)}<span>{t}</span><span style="color:{FAINT}">{enc}</span></div>'
    content = f'''<div style="flex:1;min-width:0;overflow:hidden;padding:20px 32px"><div style="max-width:760px;display:flex;flex-direction:column;gap:18px">
<div style="font-size:20px;font-weight:600">Library files</div>
{sec("Where files are kept", where("server","Example Studio","cleis.example-studio.com","38 GB") + where("cloud","Strategy","OneDrive · Cleis/Strategy","4 GB") + where("drive","Private","This computer + GitHub copy","1 GB"))}
{sec("On the server, folders follow the Library", f'<div style="padding:12px 14px;display:grid;grid-template-columns:1fr 1fr;gap:16px"><div><div class="lbl" style="padding-bottom:6px">In Cleis</div>{tree(0,"Clients","")}{tree(1,"Example Hotels","")}{tree(2,"Brand film","")}{tree(1,"Example Print","")}{tree(0,"Workflows","")}</div><div><div class="lbl" style="padding-bottom:6px">On the server</div>{tree(0,"Clients","")}{tree(1,"Example Hotels","")}{tree(2,"Brand film","8 files .cleis")}{tree(1,"Example Print","")}{tree(0,"Workflows","")}</div></div><div class="row" style="min-height:44px;padding:0 14px;border-top:1px solid {LINE};gap:10px"><span style="flex:1">Hide folder and file names on the server<div style="font-size:11px;color:{FAINT}">Off: the server sees names and sizes, never contents.</div></span>{switch(False)}</div>', "Same names, same tree. A file keeps its name with .cleis added; moving it in Cleis moves it on the server.")}
{sec("Readable without Cleis", opt(True,"Encrypted, with an open format","Anyone with the recovery key opens the folder with the free cleis-files tool, even if Cleis is gone.","End-to-end · default") + opt(False,"Plus a readable copy on this computer","Cleis keeps D:\\Cleis Library up to date: ordinary files any app can open.","Readable by anyone using this computer") + opt(False,"Readable files on the server","For this space only. The server and its admins can read them.","Leaves end-to-end encryption", ORANGE))}
{sec("Versions", f'<div class="row" style="min-height:44px;padding:0 14px"><span style="flex:1">Versions kept per file</span>{boxed("10")}</div>')}
</div></div>'''
    return side + content

if __name__ == "__main__":
    cards = dict(cal2.CARDS)
    cards[1] = [cal2.CARDS[1][0], card("Homepage wireframes", "2h · Site redesign", ACC_TEXT, ("lea",), sel=True), cal2.CARDS[1][2]]
    write("Lib-Task", shell2("Calendar — task", "Calendar", cal2.sidebar() + cal2.center(cal2.week_grid(cards), title="Nov 30 – Dec 4") + task_panel()))
    write("Lib-Insert", shell2("Library — new page", "Library", lib_side("hotels") + insert_page(), primary="New page"))
    write("Lib-Files", shell2("Library — files", "Library", lib_side("hotels") + files_page(), primary="New page"))
    open("project/Lib-Viewer.dc.html", "w").write(viewer())
    write("Settings-Files", shell2("Settings — Library files", "Settings", settings_files(), primary=None, h=1060))
