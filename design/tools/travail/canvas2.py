import json
rows = [
 ("rowA", "Calendar — views", [("Main","Week — cards without hours, weekend folded"),("Cal-Month","Month — weekends shown"),("Cal-Team","Team — one line per person shown"),("Cal-Agenda","Agenda — list by day")]),
 ("rowB", "Calendar — actions", [("Cal-People","Show colleagues — large organisation, sharing of my calendar"),("Cal-New","New event — Mine, Team or selected people"),("Cal-Meeting","Meeting — one notes page"),("Lib-Task","Task opened from a card"),("Notifications","Invitations and reminders"),("Settings-Calendar","Settings › Calendar")]),
 ("rowC", "Library (ex Pages) — projects, tables, pages", [("Lib-Projects","Projects — a table in the Library"),("Lib-Project","A project — tasks, files, notes"),("Lib-Table","Table with long text — social media planning"),("Lib-Wiki","Page — tabs, toggles, PDF and 3D embedded"),("Lib-Insert","New page — templates and insert menu")]),
 ("rowD", "Library — files", [("Lib-Files","Files of a folder"),("Lib-Viewer","Viewer window — 3D, PDF, video, images"),("Settings-Files","Settings › Library files — where and how files are kept")]),
 ("rowE", "Everywhere", [("Contact","Contact — Activity, groups that fold"),("Search","Search — Ctrl+K across Cleis"),("Capture","Quick capture — Ctrl+Alt+N"),("Health-Task","Health — a weak password becomes a task")]),
 ("rowF", "Backup — the Projects tab of the first round", [("Tasks","My tasks (first round)"),("Board","Project board (first round)"),("Task","Task (first round)")]),
]
H = {"Settings-Calendar": 1180, "Settings-Files": 1060}
boards, order, notes = {}, [], {}
y = 0
for rid, title, items in rows:
    notes[rid] = {"x": 0, "y": y - 260, "text": title, "kind": "title1", "maxW": 6000}
    x = 0; hmax = 0
    for f, t in items:
        h = H.get(f, 900)
        boards[f + ".dc.html"] = {"x": x, "y": y, "w": 1440, "h": h, "title": t, "expand": "fill"}
        order.append(f + ".dc.html")
        x += 1520; hmax = max(hmax, h)
    y += hmax + 420
c = json.load(open("project/canvas.json"))
c["boards"] = boards; c["order"] = order; c["notes"] = notes
c["title"] = "Cleis — Agenda, tâches, réunions, projets, pages"
json.dump(c, open("project/canvas.json", "w"), ensure_ascii=False, indent=1)
print(order)
