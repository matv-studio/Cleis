import json
c = json.load(open("project/canvas.json"))
rows = [
 ("rowA", "Calendar — views", 0, [("Main","Week — cards without hours"),("Cal-Month","Month — weekends shown"),("Cal-Team","Team — by team, people in detail or summed up"),("Cal-MyTasks","My Tasks — the day, subtasks on the right")]),
 ("rowB", "Calendar — actions", 1320, [("Cal-People","Show colleagues — large organisation"),("Cal-New","New — one form for events and tasks"),("Cal-Meeting","Meeting — one notes page"),("Lib-Task","Task opened from a card"),("Notifications","Bell — invitations, reminders, mentions"),("Settings-Calendar","Settings › Calendar")]),
 ("rowC", "Library — projects, tables, pages", 2920, [("Lib-Projects","Projects — a table in the Library"),("Lib-Project","A project — tasks, files, notes"),("Lib-Table","Table with long text"),("Lib-Wiki","Page — emoji or Cleis icon"),("Lib-New","New page — template and protection"),("Lib-Templates","Template options — columns, views, project page"),("Lib-Insert","Insert menu")]),
 ("rowD", "Library — files", 4240, [("Lib-Files","Files of a folder"),("Lib-Viewer","Viewer window — 3D by Obview 3D"),("Settings-Files","Settings › Library files — protection by folder"),("Panels","Side panels — closed sidebar, right panel resized")]),
 ("rowE", "Everywhere", 5560, [("Contact","Contact — Activity, groups that fold"),("Search","Search — Ctrl+K"),("Capture","Quick capture — Ctrl+Alt+N"),("Health-Task","Health — personal or organisation"),("Health-Change","Change opens the vault with the generator"),("Settings-Tabs","Settings › Preferences — tab order")]),
]
H = {"Settings-Calendar": 1180}
backup = {k: v for k, v in c["boards"].items() if k in ("Tasks.dc.html", "Board.dc.html", "Task.dc.html")}
boards = {}
order = []
for rid, title, y, items in rows:
    note = c["notes"].get(rid, {})
    note.update({"x": 0, "y": y - 260, "text": title, "kind": "title1", "maxW": 10000})
    c["notes"][rid] = note
    for k, (f, t) in enumerate(items):
        boards[f + ".dc.html"] = {"x": k * 1520, "y": y, "w": 1440, "h": H.get(f, 900), "title": t, "expand": "fill"}
        order.append(f + ".dc.html")
boards.update(backup)
order += ["Tasks.dc.html", "Board.dc.html", "Task.dc.html"]
c["boards"] = boards; c["order"] = order
c["notes"]["stickyNew"] = {"x": 9120, "y": 1320, "w": 440, "size": "m", "fill": "gray",
  "text": "One form. The box before the title says what Cleis understood: a fixed time and other people = an event (they get an invitation in the bell); otherwise a task (the people it names get it in My Tasks, accepted by default). One click on the box changes it."}
c["notes"]["stickyFiles"] = {"x": 6080, "y": 4240, "w": 440, "size": "m", "fill": "gray",
  "text": "Viewers, chosen per file type and per computer: images and PDF in Cleis (CPU), video by the system's player (hardware decoding of the integrated GPU), Office by the system preview or Cleis's own reader, 3D by Obview 3D, HTML in the system's web view."}
json.dump(c, open("project/canvas.json", "w"), ensure_ascii=False, indent=1)
print(len(order))
