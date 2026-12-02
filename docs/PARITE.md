# Parité des onglets (D-161, 30/11 – 01/12/2026)

Contrôle demandé par l'utilisateur pour éviter les oublis d'une fonction ajoutée à un onglet et
pas aux autres. À relire avant toute fonction nouvelle d'un onglet : si elle a un sens ailleurs,
elle y va dans le même lot, ou une ligne ici dit pourquoi pas.

Légende : ✓ présent · — sans objet (avec la raison) · ✗ manque (lot et raison).

## Barre latérale

| Fonction | Vault | Contacts | Library | Calendar |
|---|---|---|---|---|
| Raccourcis masquables (œil en Customize, clic droit, Préférences) | ✓ | ✓ (clic droit ajouté D-161) | — (Favorites est une section repliable) | — (couches From Cleis cochables) |
| Mode Customize | ✓ | ✓ | — (ordre par glisser dans l'arbre) | — |
| Sections repliables | ✓ | ✓ (D-161, sections, étiquettes) | ✓ | ✓ (D-161 : Calendars, People, From Cleis) |
| Corbeille (restaurer, supprimer, vider ; même page, `trash::common`, D-184) | ✓ | ✓ | ✓ | — (D-166 : retirée à la demande de l'utilisateur ; suppression définitive, Ctrl+Z) |
| Menu clic droit de la corbeille | ✓ | ✓ (D-161) | ✓ | — (D-166) |
| Columns en menu sous son bouton (glisser, case, Shown / Hidden ; D-184) | ✓ | ✓ | ✓ | — |
| Sélection au rectangle (D-184) | — | — | ✓ (blocs) | ✓ (cartes) |
| Import | ✓ (CSV, Bitwarden) | ✓ (D-161 : 3 étapes comme le Vault) | ✓ (Notion) | — (agenda Outlook en lecture : « En suspens » 17) |
| Barre masquable (bouton + Ctrl+\\) | ✓ (D-161) | ✓ (D-161) | ✓ | ✓ |
| Largeur réglable par son bord | ✓ (D-161) | ✓ | ✓ | ✓ (D-161) |
| Ligne choisie : fond qui apparaît en fondu | ✓ (D-161) | ✓ (D-161) | ✓ (arbre : `Flip`) | — (cases cochées) |

## Liste et éléments

| Fonction | Vault | Contacts | Library | Calendar |
|---|---|---|---|---|
| Ctrl+Z / Ctrl+Shift+Z (Ctrl+Y sous Windows) | ✓ (D-161) | ✓ (D-161) | ✓ (audit 01/12 : dernier changement de la Library, quelle que soit la page ; Ctrl+Y) | ✓ (audit 01/12 : rétablir ajouté) |
| Ctrl+F : la recherche de l'onglet | ✓ | ✓ (D-161) | ✓ (D-161) | ✓ (D-161 : boîte de recherche) |
| Ctrl+N : nouvel élément | ✓ | ✓ | ✓ | ✓ |
| Sélection multiple et actions groupées | ✓ (D-161 : Ctrl/Maj+clic) | ✓ (D-161) | ✓ (cases des tables) | — (une carte à la fois, glisser) |
| Dupliquer (menu, Ctrl+D) | ✓ | ✓ (D-161) | ✓ (Ctrl+D : audit 01/12, page visée ou ouverte) | ✓ (Ctrl+D : audit 01/12, carte visée ou montrée) |
| Suppr → corbeille | ✓ | ✓ | ✓ (blocs ; page visée par son menu : audit 01/12, jamais la page ouverte) | Suppr efface (D-166), Ctrl+Z la rend |
| Raccourci affiché dans le menu (réglé en Paramètres › Shortcuts) | ✓ | ✓ (audit 01/12) | ✓ (audit 01/12) | ✓ (audit 01/12) |
| Où l'élément apparaît ailleurs (Linked) | — (contacts liés) | ✓ (audit 01/12 : éléments du Vault, événements et tâches, pages de la Library) | ✓ (mentions, champs Contact) | ✓ (personnes, From Cleis) |
| Exporter | ✓ (export chiffré seulement : pas de CSV en clair des mots de passe, D-183) | ✓ (vCard) | ✓ (page en Markdown : audit 01/12) | ✓ (.ics, lien publié : D-163) |
| Lignes de dossier repliables dans la liste | ✓ (D-161) | ✓ (D-161) | ✓ (groupes de table) | — |
| Colonnes choisies et largeurs | ✓ | ✓ | ✓ | — |
| Vue Table / Cartes | ✓ | ✓ | ✓ (vues) | ✓ (Day, Week, Month, Team) |
| Menu clic droit d'un élément | ✓ | ✓ | ✓ | ✓ |
| Menu clic droit du vide | ✓ | ✓ | ✓ | ✓ (jour) |
| Glisser vers un dossier | ✓ | ✓ | ✓ | — (glisser vers un jour) |
| Bouton Email : appli de messagerie vérifiée | — | ✓ (Windows, Mac D-161) | — | — |

## Mouvement (charte : 120–190 ms, aucun si le système le demande)

| Changement d'état | Avant D-161 | D-161 |
|---|---|---|
| Onglet changé | page qui glisse (`tab_in`) | + contour de l'onglet actif qui glisse |
| Commandes segmentées (Day/Week/Month, Grid/Team, Table/Cards, réglages, vues de table…) | saut | surlignage qui glisse (`slide_seg`, `slide_under`, `slide_layer`) |
| Semaine / mois suivant | fondu | glisse depuis son côté ; petit calendrier : fondu |
| Message (toast) | apparition sèche | monte en fondu, s'efface avant de partir |
| Case cochée | sèche | la coche grandit (`tick_in`) |
| Barre latérale réaffichée | sèche | glisse depuis son bord (`side_in`) |
| Ligne choisie d'une barre latérale | sèche | fond en fondu (`active_bg`) |
| Barre Customize, barre de sélection multiple | sèche | se déplie (`unfold`) |
| Import : étapes | — | `page_in` |
| Menus, dialogues, panneaux, dépliages | ✓ (D-156, D-160) | — |

Non fait, avec la raison :
- **Sorties** (menu, dialogue, panneau qui se ferment) : GPUI retire l'élément au rendu suivant ;
  une animation de sortie demande de garder chaque élément vivant le temps de sa fermeture, pour
  chaque menu de l'appli. À reprendre si GPUI propose une présence différée.
- **Survol** : GPUI applique `.hover` sans transition (pas d'interpolation de style).
- **Lignes ajoutées à une liste virtualisée** (`uniform_list`) : une animation par ligne rejouerait
  à chaque défilement ; les listes non virtualisées (arbre, blocs, cartes) glissent déjà (`Flip`).
