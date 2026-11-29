# Cleis — Calendrier, tâches, réunions, projets, pages : conception

Proposition du 29/11/2026. Rien n'est codé. Les choix encore ouverts sont en fin de document (§ 11).
Maquettes (troisième tour : 27 écrans + 3 en backup, thème sombre, à valider ; voir § 12 et § 13) : canevas « Cleis — Agenda, tâches, réunions, projets,
pages » (https://claude.ai/artifact/NnZejvDHRFYBXkP13heQfe) : semaine du calendrier, réunion,
calendrier d'équipe, mes tâches, tableau d'un projet, tâche ouverte, page de compte rendu, fiche
contact reliée, saisie rapide (raccourci global proposé : Ctrl+Alt+N, Ctrl+Shift+Space étant
l'accès rapide).

## 1. Le principe : un seul socle, des objets reliés

Cleis a déjà ce qu'il faut sous ces nouvelles fonctions :

- **Espaces** (personnels ou d'organisation) avec leurs clés et leurs rôles (`See`, `Fill`, `Edit`,
  `Delete`, `Manage`, `Audit`) ; le serveur vérifie les droits sans jamais lire le contenu.
- **Enregistrements scellés** (`records` : `kind`, `id`, `space`, `sealed`, `rev`, `updated`),
  AAD = `kind:id:space`, synchronisés sans déchiffrement.
- **Personnes** : contacts (externes) et membres de l'organisation (internes).
- **Tables** : colonnes personnalisées, formules, filtres, groupes, vues liste / cartes.
- **Journal** chaîné (activité), recherche locale, raccourcis globaux, zone de notification.

Les nouvelles fonctions ne sont donc pas des applications à côté : ce sont **de nouveaux types
d'objets** dans les mêmes espaces, chiffrés de la même façon, avec les mêmes rôles, et **reliés
entre eux par un seul mécanisme de liens**. C'est ce mécanisme qui fait l'intégration : un contact
« sait » ses réunions, une tâche « sait » son projet et la page où elle est née, un élément du
coffre « sait » la tâche qui demande de changer son mot de passe.

Nouveaux `kind` d'enregistrements : `event`, `task`, `project`, `page`, `reply` (réponse à une
invitation), `comment`. Les existants (`entry`, `contact`) gagnent la même capacité de liens.

## 2. Les deux références communes

### 2.1 `ObjectRef` — un lien vers n'importe quoi

```
ObjectRef { kind: Entry | Contact | Event | Task | Project | Page, id }
```

- Chaque objet garde **ses liens sortants** dans son contenu scellé (`links: Vec<Link>`, avec un
  rôle : `related`, `mentioned`, `agenda`, `minutes`, `created_from`, `blocks`, `about`…).
- Les **liens entrants (rétroliens)** ne sont jamais stockés : le serveur ne peut pas les
  indexer (tout est chiffré). Chaque appareil construit un **index local** au déverrouillage et
  le tient à jour à chaque enregistrement reçu ou modifié. C'est cet index qui alimente les
  panneaux « Lié à » de chaque inspecteur.
- Un lien vers un objet que l'utilisateur **ne peut pas lire** (autre espace, rôle insuffisant)
  s'affiche comme « élément non accessible », sans titre : rien ne fuit d'un espace à l'autre.
- `Contact::linked_entries` (déjà présent) devient un cas particulier de ce mécanisme ; migration
  sans perte.

### 2.2 `PersonRef` — une personne, interne ou externe

```
PersonRef = Member(MemberId)      // membre de l'organisation
          | Contact(ContactId)    // fiche du carnet
          | Email(String)         // adresse seule (invité ponctuel)
```

- Un membre peut avoir **sa fiche contact** (lien `Member ↔ Contact`) : la fiche montre alors
  aussi ses tâches assignées et ses réunions.
- Partout où l'on choisit quelqu'un (assigné, participant, mention `@`), un seul sélecteur
  propose membres puis contacts, avec recherche ; une adresse inconnue devient `Email(…)` et peut
  être enregistrée comme contact ensuite.
- Les rôles s'appliquent : on ne peut assigner une tâche d'un espace d'organisation qu'à un
  membre qui a accès à cet espace (sinon il ne pourrait pas la lire).

## 3. Calendrier

### 3.1 Modèle d'un événement

Modèle interne calqué sur **JSCalendar** (RFC 8984, révision « 2.0 » en cours à l'IETF) plutôt
que sur iCalendar : JSCalendar a été conçu sans les ambiguïtés d'iCalendar, notamment ses règles
de répétition, et se traduit sans perte vers et depuis iCalendar (RFC 5545), qui reste le format
d'échange (import, export, invitations).

- `title`, `description` (texte court ; le contenu riche va dans une page liée), `color`.
- `start` en **heure locale + fuseau IANA** (`Europe/Paris`), `duration`, `show_without_time`
  (journée entière). Jamais stocké en UTC seul : une règle de fuseau qui change ensuite
  fausserait les heures futures (écueil cité par JSCalendar).
- `recurrence_rules` (RRULE), `recurrence_overrides` (exceptions : occurrence déplacée, annulée,
  modifiée), `excluded`.
- `locations` (adresse, lien vers une fiche contact « lieu »), `virtual_locations` (lien de visio).
- `participants: Vec<Participant>` (`PersonRef`, rôle : organisateur / requis / facultatif,
  réponse) — c'est ce qui fait d'un événement une **réunion** (§ 5).
- `alerts` (rappels : 10 min avant, la veille 9 h…), `status` (confirmé, provisoire, annulé),
  `busy` (occupé / libre), `links` (§ 2.1).

### 3.2 Calendriers = espaces

- Un **calendrier est un espace** (ou un dossier d'espace) : « Mon calendrier » dans le coffre
  personnel, « Équipe », « Rendez-vous clients »… dans l'organisation. Les droits sont donc déjà
  là : qui voit, qui modifie, qui supprime.
- Couleur et visibilité (afficher / masquer) par calendrier, comme les dossiers aujourd'hui.

### 3.3 Calques calculés (rien n'est stocké en double)

Le calendrier affiche aussi, en lecture, des éléments **calculés** à partir des autres objets :

| Calque | Source | Clic |
|---|---|---|
| Anniversaires | `Contact::birthday` (déjà la base de « Birthdays soon ») | ouvre la fiche |
| Renouvellements | abonnements des éléments du coffre (D-120 à D-122) | ouvre l'élément |
| Échéances | tâches avec date limite | ouvre la tâche |
| Jalons | jalons des projets | ouvre le projet |

Chaque calque s'allume ou s'éteint ; aucun n'existe sur le serveur.

### 3.4 Vues

Jour, semaine (par défaut), mois, **agenda** (liste chronologique), et **planning d'équipe**
(une ligne par membre, pour trouver un créneau). Glisser pour créer, déplacer, redimensionner ;
glisser une tâche sur une heure crée un **bloc de travail** (un événement lié à la tâche).

### 3.5 Rappels

Les rappels sont **calculés et déclenchés par l'appli** (notification système, zone de
notification) : le serveur ne peut pas les envoyer, il ne lit pas les événements. Cleis tourne
déjà en arrière-plan (ouverture à la connexion) : c'est suffisant tant que l'ordinateur est
allumé. Un rappel manqué (ordinateur éteint) s'affiche au réveil.

## 4. Tâches

### 4.1 Modèle

- `title`, `description` (court ; détail dans une page liée), `status`, `priority`,
  `assignees: Vec<PersonRef>` (membres), `due` (date ou date + heure, fuseau), `start`,
  `estimate`, `checklist`, `recurrence` (sous-ensemble de RRULE : chaque lundi, le 1er du mois…,
  la suivante créée quand l'une est terminée), `parent` (sous-tâches), `blocked_by`
  (dépendances), `project`, `links`, champs personnalisés (§ 6.2).
- **Statuts** : une liste par projet (par défaut : À faire, En cours, En revue, Fait, Annulé),
  chacun rattaché à une **catégorie fixe** (à faire / en cours / terminé / annulé) pour que les
  vues transverses (« mes tâches », échéances, rapports) comprennent tous les projets.

### 4.2 Où une tâche apparaît

- **Mes tâches** (tous espaces confondus) : en retard, aujourd'hui, cette semaine, plus tard.
- **Le projet** : liste, tableau (Kanban par statut), chronologie (Gantt léger avec
  dépendances), calendrier.
- **Le calendrier** : son échéance (calque), ses blocs de travail.
- **La fiche du contact** lié (« appeler le client », « relancer le devis »).
- **L'élément du coffre** lié : le rapport Health peut créer une tâche « Changer le mot de
  passe faible de X », assignée au propriétaire de l'élément ; la tâche se ferme quand le mot de
  passe change.
- **La page** où elle a été créée (case à cocher dans une page = tâche réelle, § 7.3).

### 4.3 Saisie rapide

Un raccourci global (comme Fill best match) ouvre une petite fenêtre de saisie : « Relancer
Camille vendredi 10h #Site-web @Hugo » → tâche, échéance, projet et assigné reconnus. Même
fenêtre pour un événement (« Réunion lundi 14h-15h avec Camille »).

## 5. Réunions

Une réunion est **un événement avec des participants**, plus trois liens :

1. **Ordre du jour** : une page liée (rôle `agenda`), préparée avant, éventuellement depuis un
   **modèle** (point d'équipe, rendez-vous client, revue de projet).
2. **Compte rendu** : une page liée (rôle `minutes`), créée d'un clic pendant la réunion, avec les
   participants déjà mentionnés.
3. **Actions** : les cases cochables du compte rendu sont des tâches réelles (assignées,
   datées), liées à la réunion (`created_from`) et au projet de la réunion s'il y en a un.

### 5.1 Invitations internes (membres)

- L'événement vit dans un espace auquel les participants ont accès : il apparaît dans leur
  calendrier à la synchronisation suivante, sans e-mail.
- **Réponses sans conflit** : chaque participant écrit **son propre** enregistrement `reply`
  (`id` = événement + membre) avec accepte / refuse / peut-être / propose un autre horaire.
  L'organisateur ne réécrit pas l'événement à chaque réponse : la fusion « dernier gagnant » ne
  peut donc pas perdre une réponse.
- Un membre invité dans un espace qu'il ne peut pas lire reçoit une **copie** dans son espace
  personnel (créée par l'organisateur avec la clé publique du membre, comme les clés d'espace
  aujourd'hui), mise à jour à chaque modification de l'original.

### 5.2 Invitations externes (contacts)

Standard **iMIP** (RFC 6047) : un e-mail avec la partie `text/calendar; method=REQUEST` ; le
destinataire répond depuis son agenda (Outlook, Gmail, Apple…) par un `REPLY`. Deux chemins
possibles (choix au § 11) : envoi par le serveur de l'organisation (`delivery.rs` envoie déjà des
e-mails) ou par la messagerie de l'utilisateur (fichier `.ics` joint). Dans les deux cas,
l'invitation quitte le chiffrement de bout en bout : c'est inévitable pour un destinataire hors
de Cleis, et l'interface le dit au moment d'inviter.

### 5.3 Trouver un créneau

Le planning d'équipe montre les plages **occupées** des membres. Pour ne rien révéler de plus,
chaque membre peut publier dans l'organisation un enregistrement `freebusy` (scellé, lisible par
les membres) qui ne contient que des plages occupées, sans titre ni participants, recalculé par
son appli.

## 6. Projets

### 6.1 Modèle

`name`, `icon`, `color`, `status` (en préparation, actif, en pause, terminé), `owner` (membre),
`members`, `start`, `target`, `milestones` (date + nom), `client` (lien contact ou société),
`statuses` (§ 4.1), `fields` (§ 6.2), `home_page` (page d'accueil du projet), `links`.

Un projet vit dans un espace : ses tâches, ses réunions et ses pages aussi (même clé, mêmes
droits). Un projet « client » peut ainsi être partagé à un sous-ensemble de l'équipe.

### 6.2 Champs et vues : le moteur de tables existant

Les tâches d'un projet sont une **table** au sens où Cleis l'entend déjà : colonnes intégrées
(statut, assigné, échéance…), colonnes personnalisées (texte, nombre, montant, date, choix,
case, **formules** — le moteur de `formula.rs` sert tel quel : « jours restants », « budget
consommé »…), filtres, groupes, tri, largeur et ordre des colonnes. Les vues s'enregistrent par
projet : liste, tableau, chronologie, calendrier.

### 6.3 Tableaux de bord

- **Projet** : avancement (tâches terminées / total, par jalon), en retard, charge par membre.
- **Équipe** (admins) : charge de chaque membre sur tous les projets (somme des estimations des
  tâches ouvertes par semaine), réunions de la semaine.

## 7. Pages (façon Notion)

### 7.1 Modèle

Une page est un **document de blocs** : titre, icône, couverture, et une liste de blocs
(paragraphe, titres, listes, case à cocher, citation, encadré, code, tableau simple, image,
fichier, séparateur, **vue intégrée**, **lien vers un objet**). Les pages forment un **arbre**
(sous-pages) dans chaque espace, avec un menu latéral comme les dossiers.

### 7.2 Édition à plusieurs : pourquoi les pages ont besoin d'autre chose

La synchronisation actuelle garde, pour chaque enregistrement, **la version modifiée en dernier**.
Pour un événement ou une tâche, c'est presque toujours suffisant (une fusion champ par champ,
§ 9.1, couvre le reste). Pour une page éditée à deux, c'est une perte de texte assurée. Les pages
utilisent donc un **CRDT** (structure qui fusionne les modifications concurrentes sans perte) :

- **Loro** (cœur en Rust, licence MIT) est le candidat principal : texte riche de type Peritext,
  arbre déplaçable (pour l'arbre des pages et des blocs), listes déplaçables, historique
  rejouable. Son protocole de synchronisation a une variante chiffrée de bout en bout où le
  serveur ne déchiffre jamais rien et ne lit que des en-têtes — exactement le modèle de Cleis.
  Attention : la partie Rust de ce protocole est sous licence AGPL ; Cleis n'en reprendrait que
  l'idée (en-têtes en clair, contenu AES-GCM avec en-tête en AAD), réécrite sur `cleis-crypto`.
- Alternatives : Automerge (Rust, plus mûr côté données JSON, texte riche plus récent), Yrs
  (portage Rust de Yjs, le plus utilisé côté éditeurs web).
- Stockage : un enregistrement `page` (instantané Loro scellé) + des **mises à jour scellées**
  envoyées au serveur ; les appareils compactent (nouvel instantané) de temps en temps.
  Édition en direct quand deux personnes sont sur la même page (le serveur relaie les mises à
  jour chiffrées) ; sinon fusion à la synchronisation suivante.

### 7.3 Ce qui relie les pages au reste

- **Mentions** `@` : personne (membre / contact), date (devient un rappel si on veut), objet
  (tâche, événement, élément du coffre, projet, page). Chaque mention est un lien (§ 2.1) : la
  cible la voit dans ses rétroliens.
- **Cases à cocher = tâches** : une case dans une page peut devenir une tâche réelle (assignée,
  datée, rangée dans un projet) sans quitter la page ; cocher l'un coche l'autre.
- **Vues intégrées** : un bloc affiche une vue filtrée d'une table (tâches du projet, réunions
  de la semaine, contacts « Client », éléments du coffre « Renouvellement bientôt »). C'est
  l'équivalent des « bases de données » de Notion, sauf que la base existe déjà : ce sont les
  objets de Cleis.
- **Modèles** de page (compte rendu, cahier des charges, fiche client) avec blocs et vues déjà
  posés.
- Une page peut être la **page d'accueil** d'un projet, d'une réunion, d'un contact (notes
  riches de la fiche).

## 8. Où tout cela s'affiche (navigation)

Onglets actuels : Vault, Contacts, Health, Activity, Settings. Proposition (à mettre en
maquette, choix au § 11) :

- **Agenda** : calendrier + colonne « Aujourd'hui » (tâches du jour, réunions, rappels).
- **Projets** : liste des projets, « Mes tâches », vues d'un projet, tableaux de bord.
- **Pages** : arbre par espace, recherche, modèles.
- Chaque inspecteur (élément, contact, tâche, événement, projet) garde la même forme
  (l'essentiel + « Add a field », D-119) avec un bloc **« Lié à »** commun : les rétroliens,
  groupés par type, et « + Lier » qui cherche dans tout Cleis.
- **Recherche globale** (Ctrl+K) sur tous les types, résultats groupés.

## 9. Ce qui change sous le capot

### 9.1 Fusion champ par champ

Aujourd'hui la fusion garde l'enregistrement entier modifié en dernier. Deux personnes qui
changent l'une le statut, l'autre l'échéance d'une même tâche : l'une des deux modifications est
perdue. Pour `task`, `event`, `project` (et à terme `entry`, `contact`), chaque champ porte sa
propre horloge (carte « dernier gagnant » par champ) ; la fusion se fait **sur l'appareil**,
après déchiffrement, puisque le serveur ne lit rien. Le serveur garde les versions scellées
reçues jusqu'à ce que chaque appareil les ait fusionnées.

### 9.2 Index locaux

Au déverrouillage, l'appli construit en mémoire : rétroliens (§ 2.1), occurrences des
événements répétés sur la fenêtre affichée, tâches par échéance et par assigné, texte pour la
recherche. Rien de cela n'est écrit en clair sur le disque.

### 9.3 Journal et droits

Chaque création, modification, assignation, réponse à une invitation va au journal
d'activité existant (sans contenu en clair côté serveur, comme aujourd'hui). Les rôles actuels
suffisent : `Edit` pour créer et modifier, `Delete` pour supprimer, `Manage` pour les statuts
et modèles d'un espace. À ajouter peut-être : « Commenter seulement » (§ 11).

### 9.4 Calendriers extérieurs

Par ordre de coût :

1. **Import / export `.ics`** et **abonnement à une adresse `.ics`** (lecture seule, relue
   périodiquement) : simple, sans compte.
2. **CalDAV** (iCloud, Fastmail, Nextcloud, Synology…) dans les deux sens : standard ouvert.
3. **Google Calendar / Microsoft 365** par leurs API : Cleis a déjà la connexion Google et
   Microsoft (D-104), mais lire un agenda Google est une **permission « sensible »** qui oblige
   à faire vérifier l'application par Google avant de l'ouvrir à tous.

Dans tous les cas, ce qui est synchronisé avec un service extérieur sort du chiffrement de bout
en bout : choix par calendrier, signalé dans l'interface.

## 10. Ordre de réalisation proposé

Chaque étape : maquettes validées → code → essais de bout en bout → build.

| Étape | Contenu | Pourquoi à ce rang |
|---|---|---|
| 0. Socle | nouveaux `kind`, `ObjectRef` / `PersonRef`, rétroliens, fusion champ par champ, fuseaux et RRULE | tout le reste en dépend |
| 1. Tâches et projets | modèle, Mes tâches, vues liste / tableau, liens contacts / membres / coffre, tâches du rapport Health | le plus utile tout de suite, sans fuseaux ni répétitions complexes |
| 2. Calendrier | événements, répétitions, rappels, calques (anniversaires, renouvellements, échéances), `.ics` | s'appuie sur les tâches pour les échéances et blocs de travail |
| 3. Réunions | participants, réponses, planning d'équipe, libre / occupé, invitations externes, modèles d'ordre du jour | s'appuie sur le calendrier |
| 4. Pages | CRDT, blocs, arbre, mentions, cases = tâches, vues intégrées ; ordre du jour et compte rendu deviennent des pages | le plus lourd ; réunions et projets ont alors leurs pages |
| 5. Extérieur | CalDAV, puis Google / Microsoft si voulu | après que le modèle interne est stable |

Avant l'étape 4, la description d'une tâche, d'une réunion ou d'un projet reste un texte simple ;
elle devient une page liée ensuite, sans migration perdue.

## 11. Choix à faire

1. **Où vivent ces fonctions** : dans Cleis (même coffre, même chiffrement, une seule appli) ou
   dans une appli sœur qui partage le serveur d'organisation et les contacts.
2. **Navigation** : trois onglets (Agenda, Projets, Pages) ou un seul onglet « Travail » avec une
   barre latérale.
3. **Invitations externes** : par le serveur de l'organisation (simple, le serveur voit le
   contenu de l'invitation), par la messagerie de l'utilisateur (fichier `.ics`, rien ne passe
   par le serveur), ou les deux au choix.
4. **Pages à plusieurs** : CRDT dès le départ (Loro : édition simultanée sans perte, plus lourd)
   ou d'abord des pages en Markdown fusionnées « dernier gagnant » (rapide à livrer, conflits
   possibles), CRDT ensuite.
5. **Calendriers extérieurs** : jusqu'où aller (`.ics` seul, CalDAV, Google / Microsoft avec
   vérification Google).
6. **Rôle « Commenter seulement »** : utile pour des clients invités sur un projet.

## 12. Second tour (29/11/2026, retours sur les maquettes)

Retours de l'utilisateur sur le premier canevas (trop dense, couleurs partout) et ce qui change.
Les maquettes du second tour sont sur le même canevas ; le premier tour de l'onglet Projects est
gardé en bas, rangée « Backup ».

### 12.1 Navigation
- Onglets : Vault, Contacts, **Calendar**, **Library**, Health, Activity, Settings. Plus d'onglet
  Projects (D-128) : un projet est une ligne d'une **table** de la bibliothèque (n° de dossier,
  client, type, état, facturation, personnes, échéance, avancement), sa page porte ses tâches,
  ses fichiers et ses notes ; les tâches datées vont au calendrier. C'est l'usage de la table
  « Projets Stratégie » de Notion.
- « Pages » est renommé (D-132). Nom proposé : **Library** (pages, tables et fichiers ensemble) ;
  autres : Docs, Wiki, Hub. Le panneau « Linked here » des pages est retiré.

### 12.2 Calendrier
- Vue par défaut **sans grille horaire** (D-129) : une colonne par jour, des cartes fines empilées
  (titre, heure si fixée, durée, photos des personnes) ; une heure fixe reste possible
  (« 10:00 · 1h »), une tâche n'a souvent qu'une durée (« 2h »). Mois en cartes (comme le
  « Planning studio » de Notion). Bascule **Weekends** dans la barre (repliés en une bande
  « 5–6 » qu'un clic déplie), réglage par défaut dans Settings › Calendar.
- Deux barres distinctes : `Day · Week · Month` (la période) et `Grid · Agenda · Team` (la forme).
  **Team** = une ligne par personne affichée, la semaine en colonnes, avec la charge (somme des
  durées) : remplace les onglets « Planning Rox / Camille / Matthis » de Notion. L'ancien écran
  « trouver un créneau » disparaît : les disponibilités s'affichent dans la fenêtre de création
  d'un événement.
- Couleurs (D-130) : la couleur d'un calendrier n'est que sur la **barre gauche** d'une carte, le
  corps est neutre (6 % de la couleur). « From Cleis » (échéances, jalons, renouvellements,
  anniversaires) : une seule couleur par défaut (celle des échéances), réglable par catégorie ;
  la section est en bas de la barre latérale. Colonne de droite : seulement **mes** tâches ;
  rappels alignés en bas.
- Personnes (D-131) : la barre latérale ne montre que les collègues cochés (photo + case) et les
  groupes enregistrés sur une ligne ; « + » ouvre un sélecteur avec recherche et groupes repliés
  (48 membres sans défilement infini, comme les « calendar groups » d'Outlook). Mon calendrier
  s'affiche chez les autres selon un réglage : membres de l'organisation (proposé par défaut),
  occupé seulement, personne ; les événements privés restent cachés.
- Événements d'organisation (D-131) : calendrier **Team** (nom modifiable par les admins), vu de
  tous ; ou **Selected people** : vu des participants, et de ceux qui affichent le calendrier
  d'un participant. C'est une règle d'affichage, pas un secret : un sujet confidentiel va dans
  un espace restreint (clé à part).
- Mon calendrier montre aussi les tâches que d'autres (chefs de projet) m'ont données (« from
  Hugo ») ; les miennes, données à d'autres, vont sur leur calendrier.
- Réunion : un seul **Notes** (ordre du jour avant, compte rendu après, la même page, d'un
  modèle) au lieu de deux onglets Agenda / Minutes. Une invitation externe dit qu'elle sort du
  chiffrement de bout en bout.

### 12.3 Bibliothèque et fichiers (D-132)
- Pages : onglets, blocs repliables, encadrés, texte coloré sobrement, tables avec colonnes de
  texte long (deux lignes dans la table, tout à l'ouverture), vues enregistrées, table
  verrouillée, modèles de page, menu « / ».
- Fichiers : PDF, Excel, Word, HTML, images, vidéos, modèles 3D ; **intégrés** (aperçu dans la
  page) ou **liés** (une ligne) ; visionneuse plein écran dans une fenêtre à part, avec les autres
  fichiers du dossier en bas. Chaque fichier est rangé dans un dossier de la bibliothèque, et le
  serveur crée **la même arborescence** (mêmes noms, contenu chiffré, extension `.cleis`) ;
  déplacer dans Cleis déplace sur le serveur.
- Lisible sans Cleis, trois choix par espace : chiffré dans un format ouvert, ouvert par un petit
  outil libre `cleis-files` avec la clé de récupération (défaut) ; en plus une copie lisible sur
  l'ordinateur (dossier tenu à jour) ; ou fichiers lisibles sur le serveur (sort du chiffrement
  de bout en bout). Contrepartie de l'arborescence visible : le serveur voit les noms et tailles,
  jamais le contenu ; un réglage « masquer les noms » (façon Cryptomator : noms chiffrés,
  arborescence aplatie) l'évite, au prix d'un serveur illisible sans l'outil.
- Lecteurs : PDF par Pdfium (`pdfium-render`, bibliothèque de Chromium, chargée à l'exécution) ;
  vidéo par GStreamer (`gpui-video-player` existe pour GPUI) ; 3D glTF / GLB / OBJ par un rendu
  wgpu (à choisir : `scena`, `three-d`…) ; Word, Excel, PowerPoint par l'aperçu du système
  (gestionnaires `IPreviewHandler` sous Windows, `QLPreviewView` sur Mac), sinon « Ouvrir avec » ;
  HTML dans le navigateur. À évaluer avant de coder : poids des bibliothèques, licences, essais.

### 12.4 Contacts et reste
- Fiche contact : onglet **Activity** (au lieu de Linked) avec son nombre dans un cadre (comme au
  survol de l'icône copier) ; catégories délimitées, chacune se replie d'un clic sur sa ligne.
- Photos libres de droits (licence Unsplash) pour les personnes des maquettes.
- Recherche Ctrl+K sur tout Cleis ; saisie rapide Ctrl+Alt+N ; Health crée une tâche qui se
  ferme seule quand le mot de passe change.

### 12.5 Encore ouverts
Les choix du § 11 (1, 3, 4, 5, 6) restent ; le 2 est tranché (Calendar et Library). S'y ajoutent :
nom de « Library » ; réglage par défaut du partage de mon calendrier ; réglage par défaut de
« lisible sans Cleis » ; choix des lecteurs 3D et vidéo.

## 13. Troisième tour (29/11/2026)

Retours sur le second canevas et ce qui change (décisions D-133 à D-140).

- **Onglets** : Vault, Calendar, Library, Contacts, Health, Activity, Settings ; ordre et
  affichage dans Settings › Preferences › Tabs ; Activity aux admins ; Health masqué par défaut
  pour les membres non admins.
- **Panneaux** : tout panneau latéral se redimensionne et se ferme ; état gardé par onglet.
- **Calendrier** : couleurs des cartes reprises des retouches de l'utilisateur ; vue Team par
  équipes, personne en détail ou résumée ; My Tasks au lieu d'Agenda ; une fenêtre pour
  événement et tâche (règle de devinette, un clic pour changer) ; rappel au choix ; cloche des
  notifications dans l'appli, réponse rapide aux invitations ; tâche donnée acceptée par défaut.
- **Outlook et Teams en lecture** : les réunions Teams sont des événements du calendrier Outlook.
  Deux voies : (1) Microsoft Graph, `GET /me/calendarView`, permission déléguée `Calendars.Read`
  (pas de consentement d'admin requis par défaut, mais une organisation peut l'exiger) : la
  connexion Microsoft de Cleis existe déjà (D-103), l'utilisateur ajoute la permission à
  l'application ; (2) lien `.ics` publié depuis Outlook sur le web (un admin peut l'interdire),
  lu comme tout abonnement. Rien n'est écrit dans Outlook ni Teams.
- **Library** : icônes emoji ; modèles avec options ; protection Readable (défaut) ou Encrypted
  choisie à la création, modifiable par dossier parent ; noms visibles sur le serveur par défaut.
- **Fichiers** : lecteurs par type et par système (D-139) ; 3D par Obview 3D.
- **Health** : « Change » ouvre le Vault avec le générateur ; bascule Personal / organisation.

Ouverts : la voie Outlook (Graph ou `.ics`) ; la commande `--thumbnail` d'Obview ; l'exécution du
socle (étape 0) après validation des maquettes.

## 14. Quatrième tour (29/11/2026) — version 0.3.0

Tout ce qui précède sort en **0.3.0** (D-141). Changements : couleur des cartes au choix, aucune
par défaut (D-143) ; « + New | ▾ » qui propose Event ou Task, tâches à plusieurs assignés qui
peuvent les modifier (D-144) ; personnes cochées en tête de la vue Team ; « Project Table » ; clic
droit dans la barre latérale de la Library (D-145) ; Vault : espaces et dossiers repliables comme
les groupes de même nom, icônes emoji ou Cleis (D-142, maquettes 54a–54c dans le vrai style de
Cleis, `design/maquettes/`).

## Sources

- JSCalendar, RFC 8984 : https://www.rfc-editor.org/rfc/rfc8984 ; révision 2.0 :
  https://datatracker.ietf.org/doc/html/draft-ietf-calext-jscalendarbis-15
- iMIP, RFC 6047 : https://datatracker.ietf.org/doc/html/rfc6047 ; bonnes pratiques :
  https://devguide.calconnect.org/iMIP/iMIPBest-Practices
- Loro : https://github.com/loro-dev/loro ; protocole et variante chiffrée :
  https://github.com/loro-dev/protocol
- Cryptomator, chiffrement des noms et des dossiers : https://docs.cryptomator.org/security/vault/
- pdfium-render : https://github.com/ajrcarey/pdfium-render ; gpui-video-player :
  https://lib.rs/crates/gpui-video-player
- Aperçus du système : https://learn.microsoft.com/windows/win32/shell/preview-handlers ;
  https://developer.apple.com/documentation/quicklookui/qlpreviewview
- Groupes de calendriers Outlook :
  https://support.microsoft.com/office/create-view-or-delete-a-calendar-group-04fc64f2-b658-450b-8dce-dd27ed660570
- Licence Unsplash : https://unsplash.com/license
- Microsoft Graph, permissions de calendrier : https://learn.microsoft.com/graph/api/calendar-list-events ;
  https://graphpermissions.merill.net/permission/Calendars.Read ; publication `.ics` bloquée par un
  admin : https://learn.microsoft.com/en-us/troubleshoot/exchange/outlook-on-the-web-issues/publish-calendar-option-missing-from-calendar-settings
- Media Foundation, `TransferVideoFrame` : https://learn.microsoft.com/windows/win32/api/mfmediaengine/nf-mfmediaengine-imfmediaengine-transfervideoframe
- GPUI `surface` (CVPixelBuffer) : https://docs.rs/crate/gpui/0.2.2/source/src/elements/surface.rs
- calamine : https://docs.rs/calamine/ ; hayro : https://docs.rs/hayro
- Vérification des permissions sensibles Google :
  https://developers.google.com/identity/protocols/oauth2/production-readiness/sensitive-scope-verification
