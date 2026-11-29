from gen import *
from projside import projside
import board
def fld(label, body):
    return f'<div style="display:grid;grid-template-columns:86px minmax(0,1fr);align-items:center;min-height:30px;gap:8px"><span class="lbl">{label}</span><div class="row" style="min-height:28px;padding:0 8px;border-radius:6px;background:{BG};border:1px solid {LINE2}">{body}</div></div>'
def ck(done, t):
    return f'<div class="row" style="height:26px">{i("boxck" if done else "box",15,GREEN if done else MUTED)}<span style="{"text-decoration:line-through;color:"+FAINT if done else ""}">{t}</span></div>'
def linked(ic, col, t, sub):
    return f'<div class="row" style="height:30px;padding:0 6px;border-radius:6px">{i(ic,14,col)}<span style="flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">{t}</span><span style="font-size:11px;color:{FAINT}">{sub}</span></div>'
insp = f'''<aside style="width:360px;flex:none;border-left:1px solid {LINE};background:{SURF};display:flex;flex-direction:column;overflow:hidden">
<div class="row" style="padding:12px 12px 8px;align-items:flex-start">{i("box",20,MUTED)}<div style="flex:1;min-width:0"><div style="font-size:15px;font-weight:600">Homepage wireframes</div><div style="font-size:12px;color:{MUTED}">Site redesign · created from <a href="#">Kick-off minutes</a></div></div><button class="ic" aria-label="More">{i("more")}</button><button class="ic" aria-label="Close">{i("x")}</button></div>
<div class="row" style="padding:0 12px;gap:2px;border-bottom:1px solid {LINE}"><span style="height:32px;display:flex;align-items:center;padding:0 8px;color:{ACC_TEXT};border-bottom:2px solid {ACC_TEXT};font-weight:530">Details</span><span style="height:32px;display:flex;align-items:center;padding:0 8px;color:{MUTED};font-weight:530">Comments 3</span><span style="height:32px;display:flex;align-items:center;padding:0 8px;color:{MUTED};font-weight:530">History</span></div>
<div style="flex:1;min-height:0;overflow:hidden;padding:12px;display:flex;flex-direction:column;gap:6px">
{fld("Status", f'<span style="width:8px;height:8px;border-radius:9px;background:{BLUE}"></span><span style="flex:1">In progress</span>{i("chev",12,MUTED)}')}
{fld("Assignee", f'<span class="av" style="background:{ACC_TEXT};width:20px;height:20px">LM</span><span style="flex:1">Léa Martin</span>')}
{fld("Due", f'{i("calendar",13,MUTED)}<span style="flex:1">Today, Dec 1</span>')}
{fld("Priority", f'{i("flag",13,RED)}<span style="flex:1;color:{RED}">High</span>')}
<div style="padding:10px 12px;margin-top:6px;border-radius:8px;background:{RAISED};border:1px solid {LINE}">
<div class="row"><span class="lbl" style="flex:1">Checklist</span><span style="font-size:11px;color:{FAINT}">2 / 5</span></div>
{ck(True,"Sitemap")}{ck(True,"Hero section")}{ck(False,"Services grid")}{ck(False,"Case studies")}{ck(False,"Contact block")}</div>
<div style="padding:10px 12px;border-radius:8px;background:{RAISED};border:1px solid {LINE};display:flex;flex-direction:column;gap:2px">
<span class="lbl">Blocks</span><div class="row" style="height:26px">{i("box",14,MUTED)}<span style="flex:1">Copy for the homepage</span><span class="av" style="background:#e98bb5;width:20px;height:20px">CM</span></div></div>
<div style="padding:10px 12px;border-radius:8px;background:{RAISED};border:1px solid {LINE};display:flex;flex-direction:column;gap:2px">
<span class="lbl">Work blocks</span><div class="row" style="height:26px">{i("calendar",14,ACC_TEXT)}<span style="flex:1">Today · 15:00 – 17:00</span><span style="font-size:11px;color:{FAINT}">My calendar</span></div></div>
<div style="display:flex;flex-direction:column"><div class="row"><span class="lbl" style="flex:1">Linked · 4</span><a href="#" style="font-size:12px" class="row">{i("link",12)}Link</a></div>
{linked("doc",ACC_TEXT,"Wireframe brief","Page")}{linked("users",PURPLE,"Site redesign — review","Meeting · Mon")}{linked("user","#e98bb5","Camille Martin","Contact")}{linked("key",ORANGE,"Webflow","Vault item")}</div>
<button class="btn" style="background:transparent;color:{MUTED};align-self:flex-start;padding:0 4px">{i("plus",13)}Add a field</button>
</div></aside>'''
center = board.center
html = shell("Projects — task", "Projects", projside("site") + center + insp, primary="New task")
open("project/Task.dc.html","w").write(html)
print(len(html))
