from gen import *
def projside(active):
    def it(ic, label, n, key, dot=None):
        on = key == active
        bg = f"background:{ACC_SOFT};color:{ACC_TEXT};" if on else ""
        mark = f'<span style="width:10px;height:10px;border-radius:3px;background:{dot};flex:none"></span>' if dot else i(ic,14)
        return f'<div class="row" style="height:28px;padding:0 8px;border-radius:6px;{bg}">{mark}<span style="flex:1">{label}</span><span style="color:{FAINT};font-size:12px">{n}</span></div>'
    return f'''<aside style="width:220px;flex:none;border-right:1px solid {LINE};background:{SURF};padding:10px 8px;display:flex;flex-direction:column;gap:2px">
{it("boxck","My tasks",11,"mine")}{it("user","Assigned by me",6,"byme")}{it("table","Dashboards","","dash")}
<div class="lbl" style="padding:12px 8px 4px">Example Studio</div>
{it("","Site redesign",14,"site",PURPLE)}{it("","Example Print — catalog",9,"print",GREEN)}{it("","Studio",7,"studio",BLUE)}{it("","Accounting 2027",4,"acc",TEAL)}
<div class="lbl" style="padding:12px 8px 4px">My vault</div>
{it("","Personal",3,"perso",ACC_TEXT)}
<span style="flex:1"></span>
<div class="row" style="height:28px;padding:0 8px;color:{MUTED}">{i("plus",14)}<span>New project</span></div>
</aside>'''
