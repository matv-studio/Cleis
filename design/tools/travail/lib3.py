"""Third round (30/11/2026): a Media folder shown in a page, contact types."""
from lib import *
from cal_more import field, boxed

P.update({
 "building": '<rect x="3" y="1.5" width="10" height="13" rx="1"/><path d="M6 4.5h1M9 4.5h1M6 7.5h1M9 7.5h1M6 10.5h1M9 10.5h1M7 14.5v-2h2v2"/>',
 "mask": '<path d="M2.5 3.5c2 .8 3.7 1 5.5 1s3.5-.2 5.5-1v4c0 3.3-2.5 5.5-5.5 5.5S2.5 10.8 2.5 7.5Z"/><path d="M5 7.2c.6-.5 1.4-.5 2 0M9 7.2c.6-.5 1.4-.5 2 0M6 10c1.2.8 2.8.8 4 0"/>',
 "mic": '<rect x="5.5" y="1.5" width="5" height="8" rx="2.5"/><path d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2"/>',
 "briefcase": '<rect x="1.5" y="4.5" width="13" height="9" rx="1.5"/><path d="M5.5 4.5v-1a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v1M1.5 8.5h13"/>',
 "truck": '<path d="M1.5 3.5h8v8h-8ZM9.5 6.5h3l2 2.5v2.5h-5"/><circle cx="4.5" cy="12" r="1.3"/><circle cx="12" cy="12" r="1.3"/>',
 "ruler": '<path d="M2 11 11 2l3 3-9 9Z"/><path d="m5 8 1.5 1.5M7 6l1 1M9 4l1.5 1.5"/>',
 "text": '<path d="M3 3.5h10M8 3.5v9"/>',
})

# ---------- L9 A Media folder in a page ----------
def tile(kind, name, meta, shade="#2f2f2f", sel=False):
    """A file of the grid: its picture (or a sign of its kind), its name, its size."""
    art = {
        "image": f'<div style="height:100%;background:linear-gradient(135deg,{shade},#1b1b1b)"></div>',
        "photo2": '<div style="height:100%;background:radial-gradient(circle at 30% 40%,#c9ac6e 0 18%,transparent 19%),radial-gradient(circle at 70% 60%,#e58a7a 0 14%,transparent 15%),linear-gradient(135deg,#2c3e66,#1b2238)"></div>',
        "pdf": f'<div style="height:100%;display:flex;align-items:center;justify-content:center;background:#232323"><div style="width:58%;height:78%;background:#f3f3f3;border-radius:2px;padding:8px;box-sizing:border-box"><div style="height:5px;background:#2b6be0;margin-bottom:6px"></div><div style="height:4px;width:70%;background:#bbb;margin-bottom:4px"></div><div style="height:4px;width:85%;background:#ddd;margin-bottom:4px"></div><div style="height:4px;width:60%;background:#ddd"></div></div></div>',
        "video": f'<div style="height:100%;background:linear-gradient(135deg,#3a2f26,#1a1a1a);display:flex;align-items:center;justify-content:center"><span style="width:34px;height:34px;border-radius:99px;background:rgba(0,0,0,.55);display:flex;align-items:center;justify-content:center">{i("play",14,"#fff")}</span><span style="position:absolute;right:6px;bottom:6px;font-size:10.5px;background:rgba(0,0,0,.6);padding:1px 5px;border-radius:4px;color:#fff">1:42</span></div>',
        "cube": f'<div style="height:100%;background:radial-gradient(circle at 50% 40%,#2d2d2d,#1a1a1a);display:flex;align-items:center;justify-content:center"><svg width="70" height="58" viewBox="0 0 170 140"><g fill="none" stroke="#8a8a8a"><path d="M85 10 150 45 85 80 20 45Z" fill="#3a3a3a"/><path d="M20 45v50l65 35V80Z" fill="#2c2c2c"/><path d="M150 45v50l-65 35V80Z" fill="#333"/></g></svg></div>',
        "sheet": f'<div style="height:100%;display:flex;align-items:center;justify-content:center;background:#232323">{i("sheet",28,MUTED)}</div>',
    }[kind]
    ring = f"outline:2px solid {ACC_TEXT};outline-offset:-1px;" if sel else ""
    return f'''<div style="display:flex;flex-direction:column;gap:6px">
<div style="position:relative;height:112px;border-radius:8px;overflow:hidden;border:1px solid {LINE};{ring}">{art}</div>
<div style="font-size:12.5px;font-weight:530;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{name}</div>
<div style="font-size:11px;color:{FAINT};margin-top:-5px">{meta}</div></div>'''

def media_page():
    head_btns = (seg_mini([("image", "Grid"), ("list", "List")], "Grid")
                 + f'<button class="btn" style="background:{RAISED};height:26px">{i("upload",13)}Upload</button>'
                 + f'<button class="ic" aria-label="More">{i("more")}</button>')
    grid = "".join([
        tile("photo2", "Lobby wide.jpg", "6.2 MB"),
        tile("image", "Lobby close.jpg", "5.8 MB", "#4a3a2a"),
        tile("video", "Walkthrough.mp4", "412 MB"),
        tile("pdf", "Shot list.pdf", "3 pages · 220 KB", sel=True),
        tile("cube", "Lobby scan.glb", "64 MB"),
        tile("sheet", "Gear.xlsx", "48 KB"),
    ])
    media = f'''<div style="border:1px solid {LINE};border-radius:10px;background:{SURF}">
<div class="row" style="height:40px;padding:0 10px 0 12px;gap:8px;border-bottom:1px solid {LINE}">{i("folder",15,MUTED)}<span style="font-weight:600">Rushes</span><span style="font-size:12px;color:{FAINT}">6 files · 486 MB</span><span style="flex:1"></span>{head_btns}</div>
<div style="padding:12px;display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:12px">{grid}
<div style="height:112px;border-radius:8px;border:1.5px dashed {LINE2};display:flex;flex-direction:column;align-items:center;justify-content:center;gap:6px;color:{FAINT};font-size:12px">{i("upload",16)}Drop files here</div></div></div>'''
    # An image of the page made narrower: its edge shown on hover.
    pic = f'''<div style="position:relative;width:420px;height:236px;border-radius:8px;overflow:hidden;border:1px solid {LINE}">
<div style="height:100%;background:radial-gradient(circle at 30% 40%,#c9ac6e 0 18%,transparent 19%),radial-gradient(circle at 70% 60%,#e58a7a 0 14%,transparent 15%),linear-gradient(135deg,#2c3e66,#1b2238)"></div>
<span style="position:absolute;right:3px;top:50%;transform:translateY(-50%);width:4px;height:40px;border-radius:9px;background:rgba(0,0,0,.55);border:1px solid rgba(255,255,255,.7);cursor:col-resize" title="Drag to resize"></span></div>
<div style="font-size:12px;color:{FAINT}">{i("image",12)} Moodboard.png · 1.2 MB</div>'''
    center = f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column;position:relative">
{page_head("doc","", f'{i("folder",13)}Clients<span>/</span>Example Hotels<span>/</span><span style="color:{TEXT}">Shoot day</span>')}
<div style="flex:1;min-height:0;overflow:hidden;padding:34px 0 0"><div style="width:820px;margin:0 auto;display:flex;flex-direction:column;gap:12px">
<div style="font-size:30px;font-weight:650">Shoot day</div>
<div style="color:{MUTED}">Lobby and rooftop, from 8 am. Rushes below, sorted by the team at the end of the day.</div>
{pic}
{media}
<div class="row" style="gap:8px;font-size:15px;margin-top:8px"><span>/media</span><span style="width:1.5px;height:18px;background:{ACC_TEXT}"></span></div>
{slash_menu()}
</div></div></section>'''
    return center

def seg_mini(items, active):
    out = ""
    for ic, t in items:
        on = t == active
        out += f'<span class="row" style="height:22px;padding:0 8px;gap:5px;border-radius:5px;font-size:12px;{"background:"+ACTIVE+";color:"+TEXT if on else "color:"+MUTED}">{i(ic,12)}{t}</span>'
    return f'<span class="row" style="padding:2px;gap:2px;border-radius:7px;border:1px solid {LINE2}">{out}</span>'

def slash_menu():
    item = lambda ic, t, sub="", sel=False: f'<div class="row" style="height:34px;padding:0 10px;border-radius:6px;gap:10px;{"background:"+ACTIVE+";" if sel else ""}"><span style="width:26px;height:26px;border-radius:6px;border:1px solid {LINE2};display:inline-flex;align-items:center;justify-content:center;background:{BG}">{i(ic,14,MUTED)}</span><span style="flex:1">{t}</span><span style="font-size:11px;color:{FAINT}">{sub}</span></div>'
    return f'''<div style="width:330px;border-radius:10px;background:{SURF};border:1px solid {LINE2};box-shadow:0 18px 48px rgba(0,0,0,.55);padding:4px">
<div class="lbl" style="padding:8px 12px 2px">Files</div>{item("folder","Media folder","images, PDF, video, 3D",True)}{item("upload","File","one or more")}{item("folder","Folder","a folder under this page")}{item("doc","Page","a page under this one")}</div>'''

# ---------- C1 Contact types ----------
CT = [("user", "Default", 214), ("building", "Company", 38), ("mask", "Actor", 46), ("mic", "Voice actor", 21), ("briefcase", "Client", 17), ("truck", "Supplier", 12)]

def contacts_side():
    row = lambda ic, t, n, on=False, pad=8: f'<div class="row" style="height:28px;padding:0 8px 0 {pad}px;gap:8px;border-radius:6px;{"background:"+ACTIVE+";" if on else ""}">{i(ic,14,MUTED)}<span style="flex:1">{t}</span><span style="font-size:11.5px;color:{FAINT}">{n}</span></div>'
    types = "".join(row(ic, t, n, t == "Actor", 22) for ic, t, n in CT)
    return f'''<aside style="width:230px;flex:none;border-right:1px solid {LINE};background:{SURF};padding:8px;display:flex;flex-direction:column;gap:2px">
{row("users","All contacts",348)}{row("star","Favorites",12)}{row("calendar","Birthdays soon",3)}
<div class="row" style="padding:12px 8px 4px"><span class="lbl" style="flex:1">Types</span>{i("gear",13,FAINT)}</div>{types}
<div class="row" style="height:28px;padding:0 8px 0 22px;gap:8px;color:{FAINT}">{i("plus",13)}New type</div>
<div class="row" style="padding:12px 8px 4px"><span class="lbl" style="flex:1">My contacts</span>{i("plus",13,FAINT)}</div>
{row("folder","Casting 2027",24,pad=22)}{row("folder","Agencies",9,pad=22)}</aside>'''

def contact_list():
    people = [("camille", "Camille Martin", "Actor", "Paris · 28–35"), ("nora", "Nora Lefèvre", "Actor", "Lyon · 22–28"), ("thomas", "Thomas Morel", "Actor", "Paris · 40–50"), ("sarah", "Sarah Roux", "Actor", "Lille · 30–38"), ("paul", "Paul Girard", "Actor", "Paris · 55–65")]
    rows = ""
    for k, (p, n, t, sub) in enumerate(people):
        sel = f"background:{ACC_SOFT};" if k == 0 else ""
        rows += f'<div class="row" style="height:46px;padding:0 14px;gap:10px;border-bottom:1px solid {LINE};{sel}">{ph(p,28)}<div style="flex:1;min-width:0"><div style="font-weight:530">{n}</div><div style="font-size:11.5px;color:{FAINT}">{sub}</div></div><span class="row" style="gap:4px;font-size:11px;color:{MUTED};border:1px solid {LINE2};border-radius:99px;padding:1px 7px">{i("mask",11)}{t}</span></div>'
    return f'''<section style="width:400px;flex:none;border-right:1px solid {LINE};display:flex;flex-direction:column">
<div class="row" style="height:44px;padding:0 14px;gap:8px;border-bottom:1px solid {LINE}"><span style="font-weight:600;flex:1">Actor · 46</span>{i("filter",14,MUTED)}{i("search",14,MUTED)}</div>
<div style="padding:8px 14px;display:flex;gap:6px;flex-wrap:wrap;border-bottom:1px solid {LINE}"><span class="row" style="height:24px;padding:0 8px;gap:5px;border-radius:6px;background:{RAISED};font-size:12px">Gender · Woman {i("x",11,FAINT)}</span><span class="row" style="height:24px;padding:0 8px;gap:5px;border-radius:6px;background:{RAISED};font-size:12px">Playing age 25–40 {i("x",11,FAINT)}</span><span class="row" style="height:24px;padding:0 8px;gap:5px;border-radius:6px;border:1px dashed {LINE2};font-size:12px;color:{FAINT}">{i("plus",11)}Filter</span></div>
{rows}</section>'''

def contact_editor(type_open=False):
    sec = lambda t, body: f'<div style="padding:10px 16px;border-top:1px solid {LINE}"><div class="lbl" style="padding:2px 0 6px">{t}</div>{body}</div>'
    f = lambda k, v, ic=None: field(k, v)
    chips = lambda xs: "".join(f'<span style="height:22px;padding:0 8px;border-radius:99px;background:{RAISED};font-size:12px;display:inline-flex;align-items:center;margin-right:4px">{x}</span>' for x in xs)
    common = f("Email", "camille.martin@example-agency.com") + f("Phone", "+33 6 99 00 12 34") + f("Agent", f'{ph("nora",18)}Nora Lefèvre · Example Agency')
    actor = (f("Playing age", "28–35") + f("Height", "168 cm") + f("Gender", "Woman") + f("Hair", "Chestnut · long")
             + f("Eyes", "Green") + f("Languages", chips(["French", "English", "Italian"])) + f("Skills", chips(["Dance", "Horse riding", "Stage combat"]))
             + f("Showreel", f'<span style="color:{ACC_TEXT}">vimeo.com/example-reel</span>') + f("Photos", f'{i("image",13,MUTED)}<span style="color:{MUTED}">4 files</span>'))
    add = f'<div class="row" style="height:30px;gap:6px;color:{MUTED};margin-top:4px">{i("plus",13)}Add a field</div>'
    type_row = f'''<div class="row" style="height:46px;padding:0 16px;gap:10px;border-top:1px solid {LINE};background:{SURF}"><span style="color:{MUTED};width:110px">Type</span>
<span class="row" style="height:28px;padding:0 10px;gap:7px;border-radius:7px;border:1px solid {ACC if type_open else LINE2};background:{BG}">{i("mask",14,ACC_TEXT)}Actor{i("chevD",12,MUTED)}</span>{i("info",13,FAINT)}<span style="flex:1"></span></div>'''
    menu = ""
    if type_open:
        it = lambda ic, t, sub="", on=False: f'<div class="row" style="height:32px;padding:0 10px;gap:9px;border-radius:6px;{"background:"+ACTIVE+";" if on else ""}">{i(ic,14,MUTED)}<span style="flex:1">{t}</span><span style="font-size:11px;color:{FAINT}">{sub}</span>{i("check",13,ACC_TEXT) if on else ""}</div>'
        menu = f'''<div style="position:absolute;left:126px;bottom:52px;width:280px;border-radius:10px;background:{SURF};border:1px solid {LINE2};box-shadow:0 18px 48px rgba(0,0,0,.55);padding:4px;z-index:5">
{it("user","Default","name, email, phone…")}{it("building","Company")}{it("mask","Actor","age, height, looks…",True)}{it("mic","Voice actor","voice, range, demos")}{it("briefcase","Client")}{it("truck","Supplier")}
<div style="height:1px;background:{LINE};margin:4px 0"></div>{it("plus","New type…")}{it("gear","Edit the types…","Settings › Contacts")}</div>'''
    return f'''<section style="flex:1;min-width:0;display:flex;flex-direction:column;position:relative">
<div style="padding:18px 16px 12px;display:flex;gap:14px;align-items:center">{ph("camille",64)}<div style="flex:1"><div style="font-size:22px;font-weight:650">Camille Martin</div><div style="color:{MUTED}">Actor · Paris</div></div><button class="ic">{i("star",15)}</button><button class="ic">{i("more")}</button></div>
<div style="flex:1;min-height:0;overflow:hidden">{sec("Contact", common)}{sec("Actor", actor + add)}</div>
{type_row}{menu}</section>'''

def add_field_menu():
    it = lambda ic, t, sub="": f'<div class="row" style="height:32px;padding:0 10px;gap:9px;border-radius:6px">{i(ic,14,MUTED)}<span style="flex:1">{t}</span><span style="font-size:11px;color:{FAINT}">{sub}</span></div>'
    return f'''<div style="position:absolute;left:664px;bottom:276px;width:300px;border-radius:10px;background:{SURF};border:1px solid {LINE2};box-shadow:0 18px 48px rgba(0,0,0,.55);padding:4px;z-index:5">
<div class="lbl" style="padding:6px 10px 2px">Suggested for Actor</div>{it("tag","Accents","choice")}{it("ruler","Clothing size","choice")}{it("calendar","Available from","date")}{it("doc","CV","file")}
<div style="height:1px;background:{LINE};margin:4px 0"></div><div class="lbl" style="padding:6px 10px 2px">Any kind</div>{it("text","Text")}{it("hash","Number","with a unit: cm, kg…")}{it("list","Choice")}{it("calendar","Date")}{it("link","Link")}{it("upload","Files")}{it("user","Contact")}</div>'''

if __name__ == "__main__":
    write("Lib-Media", shell2("Library — media folder", "Library", lib_side("hotels") + media_page(), primary="New page", h=1240))
    write("Contact-Types", shell2("Contacts — types", "Contacts", contacts_side() + contact_list() + contact_editor(True), primary="New contact"))
    write("Contact-AddField", shell2("Contacts — add a field", "Contacts", contacts_side() + contact_list() + contact_editor() + add_field_menu(), primary="New contact"))
