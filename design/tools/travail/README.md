# Maquettes « travail » (calendrier, bibliothèque, fichiers)

Scripts qui écrivent les artboards du canevas « Cleis — Agenda, tâches, réunions, projets, pages »
(https://claude.ai/artifact/NnZejvDHRFYBXkP13heQfe). Second tour : `kit2.py` (jetons, cartes, photos),
`cal2.py`, `cal_views.py`, `cal_more.py`, `lib.py`, `lib2.py`, `misc2.py`, `canvas2.py`.
Premier tour (backup Projects) : `gen.py`, `main.py`, `projside.py`, `tasks.py`, `board.py`, `task.py`.

Lancer depuis un dossier qui contient `project/` et `project/people/` (photos Unsplash, licence
Unsplash, non versionnées : identifiants dans `kit2.py` / `blobs.json`, téléchargées depuis
`https://images.unsplash.com/photo-<id>?w=160&h=160&fit=crop&crop=faces`).
`PUBLISH=1` remplace les photos par les fichiers déjà envoyés au canevas (`blobs.json`).
Captures : `python3 shot.py [hauteur] Nom…` (Playwright).
