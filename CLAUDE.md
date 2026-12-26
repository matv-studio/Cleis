# Cleis — mémoire de l'app

Gestionnaire de mots de passe et carnet de contacts interne (Windows, macOS), usage personnel et
d'équipe. Rust, interface GPUI (rendu GPU natif). Dépôt public `matv-studio/Cleis`.

## Reprise
1. Lire `docs/ETAT.md` (où on en est, prochaines étapes) puis `docs/DECISIONS.md` (D-01 à D-314,
   « En suspens »). Les décisions récentes priment sur les anciennes qu'elles remplacent.
   Agenda, tâches, réunions, projets, pages : `docs/CONCEPTION-travail.md` (proposition du 29/11,
   tours suivants § 12-14 ; tout pour la 0.3.0, D-141) ; scripts des maquettes : `design/tools/travail/`.
   App téléphone et tablette : `docs/CONCEPTION-telephone.md` (demandes, choix validés, questions ;
   à tenir à chaque échange sur le sujet).
2. Outils : Rust stable (voir `rust-toolchain.toml`), `cargo test --workspace`,
   `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`.
3. Maquettes : `design/maquettes/` (HTML statique, charte « Apps interne »). Captures :
   `python3 design/tools/shots.py all dark` (Playwright Chromium) → `target/captures/`.
   Canevas « Cleis — maquettes », deux copies tenues ensemble (D-300) : celui de l'utilisateur
   (https://claude.ai/artifact/Y9eQTWzQgwtWhrfcXAVsCM, autre organisation, partagé en éditeur) et
   le nôtre (https://claude.ai/artifact/LwQHLDxi4UBN999YJBAe6d) ; toute maquette validée ajoutée
   à l'un est reportée sur l'autre.
4. Appli réelle : `cargo run -p cleis-app -- --demo [--unlocked] [--tab contacts|health|settings]
   [--page account|autofill|security|sync|import|org-import|merge|members|policy|encryption|server|org-backups|join|
   profile|devices|spaces|server-here|shortcuts] [--menu filter|columns|new-column|open-code|invite|invite-code|
   new-role|new-space|rekey|server-code|super-admin|rename-space|delete-space|new-folder|folder-menu|
   delete-folder|create-elsewhere|create-folder|server-sms|server-identity|place-github|place-sftp|
   ctx-entry|ctx-space|ctx-contact|ctx-member|ctx-list|ctx-sidebar|customize|calendar|wheel|contact-photo|org-pin|policy-pin|recovery-key|confirm-remove|health-vault|rename-folder|pin-setup|erase-account|github|ctx-password|policy-access|org-password|delete-org|contacts-org|health-change|github-create|github-install|profile-menu|profile-edit|website|space-members|ctx-trash|recovery|create-server|create-server-here|pick-microsoft|pick-google|cloud-microsoft|cloud-google|onedrive|gdrive|kind-menu|birthday-cal|ctx-space-icon|search-text|price-period|sync-places|add-place|backups|filter-show|leave-refused|onedrive-folders|sign-in|sign-new|sign-edit|health-find|health-none|data-place|addresses|addresses-menu|parts|parts-locked|org-backup-list|ax-attention|inspector-min|add-field|license-keys|plans|plan-rename|groups|groups-open|contact-fields|contact-field|contact-trades|contact-trade-menu|health-ignored|health-ignore-menu|contact-trash|contact-customize|contact-import|contact-import-review|contact-import-file|ctx-contacts-sidebar|move-where|move-copy|move-switch|move-notice]
   [--no-org] [--two-orgs [--vault-tab personal]] [--org-welcome] [--import FICHIER [--review]]
   [--quick-access] [--restore] [--welcome-local|--welcome-signin] [--unlock-with hello|nothing|pin]
   [--theme light] [--lang fr] [--update 0.2.1 [--menu update]]` (`--tab activity` aussi ; Calendar :
   `--tab calendar [--cal week|day|month|month-weekends|tasks|team|trash] [--menu new-work|event-form|
   task-form|bell|people|share]` (`tasks` : fenêtre My Tasks ouverte),
   `--tab settings --page calendar`, `--cal detail|detail-task|detail-outlook|detail-google|cleis-open|picked` ; Library : `--tab library
   [--lib projects|person|board|calendar|project|workflow|grading|social|new|options|context|
   emoji|insert|trash|templates|rich|textbar|grid-menu|edit|mention|select|files|viewer|viewer-sheet|
   viewer-doc|protection|uploading|media|media-sub|media-folder|select-rows|context-page|comments-block]`, `--tab settings --page files`). Serveur : dans le dépôt Seamline (D-257,
   `matv-studio/Seamline`, cloné à côté : `../seamline`) : `cargo run -p seamline-server -- init
   --data DIR --org NOM` puis `run --data DIR --listen 127.0.0.1:8443` ; Docker et guide dans
   son `deploy/`. Captures de l'appli : `design/tools/appshots.sh` (`UI_LANG=fr` :
   en français), thème sombre seulement
   (demande du 25/11/2026 ; `THEMES="dark light"` pour les deux) (Linux : Xvfb, ImageMagick,
   `mesa-vulkan-drivers` pour le rendu logiciel llvmpipe ; paquets de compilation GPUI listés dans la CI).
5. Toute fonction d'interface nouvelle ou refaite passe d'abord par une maquette validée.
   Une fonction ajoutée à un onglet : relire `docs/PARITE.md` (D-161) et la porter aux autres
   onglets où elle a un sens, ou noter pourquoi pas.
6. Charte commune (`charte-design-apps.md`, canevas) : ne la mettre à jour que pour un gros changement
   de principe ou une nouvelle logique de boutons ou d'animations, pas à chaque lot (demande du 27/11).

## Serveur du NAS : mise à jour à la main (demande du 09/12/2026)
Le serveur est Seamline depuis le 14/12/2026 (D-257) : la commande d'installation d'une version
est dans le `CLAUDE.md` de Seamline (`SeamlineServer_X.Y.Z_x86_64.qpkg`, puis
`/etc/init.d/SeamlineServer.sh start` ; le premier remplace `CleisServer` et garde ses données).

## Règles propres à l'app
- Sign-in methods (Settings › Server) : mis de côté, l'utilisateur va changer cette fonction
  (18/12/2026, « En suspens » 23) ; n'y rien ajouter.
- **Version visée** (demandes du 11/12/2026, 15:07 et 16:04) : tout ce que l'utilisateur demande va
  dans la version de travail actuelle (celle en préparation), tant qu'il ne demande pas
  explicitement une version au-dessus ; ne rien repousser à la suivante de soi-même.
- **Auteur des commits : `Claude <noreply@anthropic.com>`.** Aucun nom ni adresse de compte personnel
  dans l'historique (D-41). Messages en anglais, à l'impératif, préfixés par la zone :
  `crypto: …`, `core: …`, `store: …`, `app: …`, `server: …`, `docs: …`, `ci: …`. Terminer par les
  lignes `Co-Authored-By` et `Claude-Session`.
- **Une seule branche : `main`** (demande du 28/11/2026, D-106). Tout est commité et poussé sur `main` ;
  ni autre branche, ni PR, ni fusion. `main` reste vert (CI à chaque poussée).
- Version (D-77, D-106, **D-188**) : construite sur les machines de l'utilisateur, pas sur GitHub.
  Méthode commune : doc projet `claude/build-ci-versions.md` (PC, iMac, accès SSH de Claude, outils
  sous `MATV_LOCAL/_Outils`). Scripts du dépôt `tools/local/` (`check.ps1`, `release.ps1`,
  `win-build.ps1`, `mac-package.sh` sur l'iMac, `detach.ps1` : hors de la
  session SSH), lancés par Claude depuis sa machine virtuelle sur le PC, par SSH (adresses, comptes et clé : doc
  projet `claude/build-ci-versions.md`, jamais dans ce dépôt public).
  Session dans le cloud : par `device_bash` (machine virtuelle du PC, clé déjà dans `~/.ssh`), qui
  joint aussi l'iMac en direct (même doc projet).
  Ordre : notes **en anglais seulement** (D-86) dans `docs/notes/vX.Y.Z.md`, commit « Version », CI
  verte ; `check.ps1 -Sha <sha>` (essais Windows + Mac) ; **quand l'utilisateur valide** :
  `gh api -X POST repos/matv-studio/Cleis/actions/workflows/tag.yml/dispatches -f ref=main -f
  'inputs[version]=vX.Y.Z' -f 'inputs[commit]=<sha>'` (étiquette, auteur Claude) ; puis
  `release.ps1 -Version vX.Y.Z` via `detach.ps1 -Watch <titre>` (Windows et les deux Mac en même
  temps depuis le 10/12/2026 ; `check.ps1` aussi, lancé pendant la CI : demande de l'utilisateur,
  tout ce qui peut tourner en parallèle y tourne) (journal ; `-Watch` ouvre sur le
  bureau du PC une fenêtre qui suit le journal, `watch.ps1` ; le Mac ouvre la sienne dans Terminal,
  `mac-live.sh` ; pourcentage et compte de cargo) : serveurs de la version de Seamline visée
  téléchargés par le `gh` du PC (brouillon compris, `SEAMLINE_FROM`), Windows, deux Mac,
  `SHA256SUMS`, brouillon par le `gh` du PC (compte matv-studio, accepté). Seamline se construit
  avant (son `CLAUDE.md`). L'utilisateur publie.
  Dossiers des builds sur le PC (demande du 15/12/2026) : par appli, `C:\MATV_LOCAL\_Interne\<App>\ci\`
  (`depot\`, `versions\vX.Y.Z\` avec `dist\` et `release.log`, `checks\<sha>\`, `scripts\`, `_obso\`) ;
  le journal d'un `detach.ps1` va dans ce dossier (`versions\vX.Y.Z\release.log`,
  `checks\<sha>\run.log`) ; `tools/local/tidy.ps1 [-App Cleis|Seamline] [-WhatIf]` range ce qui traîne
  (déplace seulement), copie dans `_Tools\_ci\tidy.ps1` (outils communs du PC : `C:\MATV_LOCAL\_Interne\_Tools\_ci`, `ssh\`, scripts réseau et WSL ; l'ancien `_Interne\_ci` n'existe plus).
  Secours GitHub : `tag.yml` avec `-F 'inputs[build]=true'`, ou `release.yml` en dispatch
  (`inputs[macos]`, `inputs[only]`). Fichiers d'une version : D-108. Notes à corriger après coup :
  `notes.yml`. Secret Google des builds locaux : `_Outils/secrets/cleis.env` (posé par l'utilisateur,
  jamais lu par Claude).
- Réglages (demande du 17/12/2026) : la page General est toujours la première de la barre des
  réglages (`settings::ACCOUNT`) ; toute page nouvelle se range après elle.
- Barres latérales (demande du 17/12/2026) : sections Organisation et Personnel séparées par un
  trait ; la section qui tient l'élément montré est posée sur un fond (comme dans Stack), dans
  chaque onglet.
- Langue : anglais pour l'interface et le code (interface traduite par `i18n/fr.json`) ; notes de
  version en anglais seulement (D-86).
- Chiffrement : aucune primitive écrite à la main ; tout passe par `seamline-crypto` (Seamline),
  qui fixe les formats (octet de version en tête). Toute nouvelle combinaison reçoit un test avec
  un vecteur officiel.
- Seamline (D-257) : serveur, chiffrement, client réseau et formats partagés (`org`, `journal`,
  `ids`, `totp`, `RECORD_KINDS`, réexportés par `cleis-core`) viennent de
  `matv-studio/Seamline` par une étiquette (`Cargo.toml` de l'espace de travail, `tag =
  "vX.Y.Z"`), changée volontairement ; un changement du serveur se fait dans Seamline, puis une
  version de Seamline publiée, puis l'étiquette ici. Les builds prennent les serveurs livrés
  (NAS, ordinateur) dans l'archive de cette version : `tools/seamline.py fetch DEST`.
- Code repris ou adapté d'un projet tiers : mention dans le fichier et dans `THIRD_PARTY.md`.
- Données d'essai fictives uniquement (domaines `example-*.com`, numéros en `99 00`).
- Pas de dépense (adhésion Apple, minutes CI macOS automatiques…) sans accord.

## Carte du code
- `crates/cleis-core` — modèle sans E/S : `billing` (facturation, D-245 : catalogue, coûts,
  devis, factures, achats, marges, numérotation, Factur-X CII), `entry`, `contact`, `column` (`FieldDef` d'un contact, D-252), `formula`, `money`, `totp`,
  `ics` (lecture et écriture iCalendar, événements Graph, D-163), `outside` (agendas Outlook et Google, liens .ics, D-163, D-165), `import_contacts` (CSV de contacts : Outlook EN/FR, Google, Thunderbird, LinkedIn, champs
  personnalisés, D-161), `import_csv`, `import_json` (Bitwarden, D-152), `import_notion` (export Markdown & CSV, D-152), `vcard`, `phone` (format des numéros par pays, D-105), `work` (événements, tâches, dates
  en jours, « From Cleis », D-148), `library` (pages CRDT Loro, blocs, champs, vues, valeurs,
  D-151 ; tableau simple `Grid`, D-153), `inline` (marques du texte d'un bloc ; `Rich` : texte en saisie et ses styles, D-153), `templates` (modèles de la Library), `web` (carte d'une page web : titre, description, site, D-171), `office` (Word, PowerPoint : parts OPC, XML, D-202), `health`, `dedupe`, `journal`, `generator`, `settings`, `text`, `autofill`
  (correspondance fenêtre ↔ éléments, séquences de remplissage), `edit` / `contact_edit` (saisie dans
  les inspecteurs), `open_code` (code à l'ouverture).
- `crates/cleis-places` — places partagées par l'ordinateur et le téléphone (D-285) : `cloud`
  (OneDrive, Google Drive, jetons), `pkce` (connexion par le navigateur, réponse sur
  127.0.0.1) ; `cleis-app/src/cloud.rs` le réexporte.
- `crates/cleis-autofill` — système : raccourcis globaux (`hotkeys.rs`), fenêtre au premier plan, adresse
  de l'onglet (UIA), remplissage (`run` + `Driver`) ; `unsafe` seulement dans
  `platform/{windows,macos,other}.rs`.
- `crates/cleis-store` — fichier coffre SQLite ; tout le sensible est scellé, AAD = `type/id/espace` ;
  `sync.rs` : fusion de deux copies sans déchiffrer (`changed`, `purged`), copie atomique ;
  `org.rs` : espaces d'organisation (`spaces.org`, `key_gen`, `records.pushed`), rechiffrement.
- `crates/cleis-media` — lecteur vidéo et audio (D-202) : `Player` (`player.rs`, fils d'images
  et de son), `video.rs` (craft-media, craft-video), `sound.rs` (anneau, rééchantillonnage, cpal),
  `convert.rs` (YUV → BGRA), `subtitles.rs` ; `probe`, `peaks`, `picture_at` ; fichiers d'essai
  `tests/data/` (repris par la démo).
- `crates/cleis-mobile` — app téléphone en GPUI (D-282, `docs/CONCEPTION-telephone.md` § 6) :
  `app.rs`, `theme.rs`, `ios.rs`, `android.rs` ; `cargo run -p cleis-mobile -- --unlocked`
  (fenêtre 390×844). `crates/cleis-android` — plateforme GPUI sur Android (reprise de
  gpui-mobile, Apache-2.0) ; APK : `tools/local/android-build.ps1 -Sha <sha>` sur le PC.
- `crates/cleis-app` — appli GPUI : `theme.rs` (jetons de la charte), `ui.rs` (composants), `app.rs`
  (états premier lancement / verrouillé / ouvert), `autofill.rs` (raccourcis, remplissages en attente,
  liens appris), `editor.rs` / `contact_editor.rs` (cases des inspecteurs), `sync.rs` (place,
  sauvegardes, export), `kit.rs` (PDF du kit d'urgence), `tray.rs` (zone de notification, ouverture à la
  connexion), `org.rs` (organisation : adhésion, synchronisation, actions admin, rapports d'activité,
  sauvegardes), `host.rs` (serveur hébergé sur cet ordinateur), `remote.rs` / `sftp.rs` (places GitHub, SFTP), `oidc.rs` (connexion Google /
  Microsoft par le navigateur), `screens/ctx.rs` (menus du clic droit, raccourcis d'un élément),
  `update.rs` + `screens/update.rs` (mises à jour depuis GitHub, D-74), `nas.rs` (serveur installé
  sur un NAS par SSH : QNAP .qpkg, systemd, D-78), `folder_org.rs` (organisation dans un dossier
  partagé : opérations signées, copie locale rejouée par `cleis_server::local`, D-78),
  `scroll.rs` (barres de défilement, clic molette, D-105), `screens/wheel.rs` (roue chromatique), `opening.rs` (ouverture par
  Windows Hello, PIN ou sans rien, fichier `<coffre>.unlock`, D-76, D-83), `screens/pin.rs` (cases du
  PIN), `github_login.rs` + `screens/github.rs` (connexion GitHub par code, D-84 ; GitHub App, D-101),
  `cloud.rs` + `screens/cloud.rs` (coffre dans OneDrive / Google Drive : connexion PKCE par le
  navigateur, jetons renouvelés, D-104 ; dossier choisi, D-110), `screens/profile.rs` (profil de Cleis en haut à droite, D-101), `screens/keys.rs`
  (Paramètres › Shortcuts, D-85), `screens/sign_in.rs` (champ Sign in et étiquettes, D-113),
  `platform/macos_ax.rs` de `cleis-autofill` (Accessibilité du Mac, D-117), `screens/erase.rs` (suppression des sauvegardes et du compte, D-82), `instance.rs` (une seule
  copie, D-75), installateur `packaging/windows/` (NSIS), `packaging/macos/` (Info.plist et icône de
  Cleis.app, image disque construite par `release.yml` avec `dmgbuild`, fond `dmg-background*.png`
  tiré de la maquette 51d par `design/tools/dmg_background.py`, D-109, D-116),
  `i18n.rs` + `i18n/fr.json` (traduction, D-73 : `tr`, `trf!`, `tr_owned`, `tr_dynamic`),
  `screens/agenda.rs` (onglet Calendar, formulaire Event / Task, Paramètres › Calendar, D-148),
  `outlook.rs` + `screens/outside.rs` (comptes Outlook par Graph et Google Calendar, abonnements .ics, publication, couleurs, D-163, D-165),
  `screens/agenda_org.rs` (calendrier de l'organisation, People, groupes, Team, cloche, réponses,
  glisser des cartes, D-149), `screens/spin.rs` (cases heures / minutes en minuteur),
  `screens/library.rs` (onglet Library : arbre, New page, options des modèles, icônes, corbeille,
  D-151), `screens/page_blocks.rs` (blocs d'une page, menu « / »), `screens/lib_files.rs` (fichiers :
  téléversement en morceaux, lecteur, aperçus, protection, Settings › Library files, D-157), `screens/lib_history.rs` (historique des versions, commentaires, D-168), `screens/lib_blocks.rs` (colonnes, sommaire, signet, équation, bloc synchronisé, aperçu, D-171), `math.rs` (LaTeX par RaTeX, SVG et contours pour le PDF, D-171), `webdav.rs` (place NAS par WebDAV, D-174), `screens/other_vault.rs` (place qui tient un autre coffre, D-172), `screens/org_move.rs` (déplacer une organisation, maquette 54, D-181), `screens/devices.rs` (ordinateurs du coffre, D-176), `cleis-autofill/src/platform/{windows,macos}_clip.rs` (collage unique, D-177), `cleis-store/src/adopt.rs` (import rescellé d'un autre coffre, D-172), `page_pdf.rs` (page en PDF,
  Geist embarquée, D-168), `screens/lib_table.rs`
  (tables, vues, valeurs, page de ligne, cases de sélection D-159), `screens/contact_fields.rs` (champs
  choisis par personne, D-252), `screens/contact_import.rs` (import des contacts en trois étapes, D-161), `screens/emoji.rs`,
  `screens/` (un fichier par écran ; `org.rs` : Members, Security policy, Encryption,
  Server, Activity, dialogues), `demo.rs` (données fictives, organisation de démo), `tests/e2e.rs`,
  `tests/org.rs` (deux fenêtres contre un vrai serveur).

## Pièges
- Texte affiché : en anglais dans le code, passé par `tr` / `trf!` (ou un composant de `ui.rs`
  qui traduit), puis l'entrée ajoutée à `i18n/fr.json`. Jamais de libellé traduit dans un id
  d'élément ni dans une donnée enregistrée (journal, coffre).
- RustCrypto 0.11 / dalek 3 : API différentes des exemples anciens (`hmac` 0.13 n'accepte plus un
  `D` générique simple : une fonction par algorithme, cf. `totp.rs`).
- `secure_delete` est activé : un enregistrement supprimé est réellement effacé du fichier.
- Arrondis monétaires : `round()` corrige l'erreur binaire (3,015 → 3,02).
- GPUI : une ligne de `uniform_list` doit avoir `.w_full()`, sinon les colonnes ne s'alignent pas.
- Essais e2e : `.test_support()` en dernier dans la chaîne (il change le type) ; sans lui l'élément est
  introuvable par `window.click(id)`.
- Argon2 non optimisé est très lent : `opt-level = 3` pour argon2/blake2/aes/sha2 en profil dev.
- Disque du conteneur : `target/` dépasse 20 Go en debug complet. Exporter `CARGO_INCREMENTAL=0
  CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_PROFILE_TEST_DEBUG=line-tables-only`.
- `seamline-crypto` n'emploie `ring` (RS256) qu'avec la fonction `rs256` (serveur) : sans elle,
  la vérification croisée de `cleis-autofill` reste possible (ring demande les en-têtes MSVC).
- Vérifier la compilation Windows/macOS de `cleis-autofill` sans machine :
  `cargo clippy -p cleis-autofill --target x86_64-pc-windows-msvc` (et `aarch64-apple-darwin`) ;
  l'appli entière ne se vérifie que sur la CI (SQLite demande le compilateur MSVC).
- Fenêtre ouverte depuis une mise à jour de `CleisApp` (Quick Access) : passer par `cx.defer`, sinon la
  nouvelle vue lit l'appli pendant qu'elle est mise à jour (panique « already being updated »).
- Une touche n'arrive à un `on_key_down` que si un élément de son sous-arbre a le focus : `track_focus`
  + `window.focus` (raccourcis Ctrl+L / Ctrl+F, enregistrement d'un raccourci).
- Captures et essais : `--demo` et les essais mettent `no_shortcuts` et `autofill.dry_run` ; jamais de
  raccourci système pris ni de frappe envoyée.
- Menus flottants : `menu_box` (avec `.occlude()`) dans `deferred(...)`, sinon le clic atteint aussi
  l'élément dessous. `Window::window_handle()` (GPUI) masque le trait de `raw-window-handle` : l'appeler
  par `HasWindowHandle::window_handle(window)`.
- Windows : jamais d'appui simulé sur Alt pour prendre le premier plan (l'appli devant affiche ses
  touches d'accès) ; `cleis_autofill::activate` utilise F22.
- Clic droit dans les essais : `w.right_click(id)` ; l'élément doit porter `.test_support()`. Les
  raccourcis d'un élément (Suppr, Ctrl+D…) ne partent que si `main_focus` a le clavier (clic sur
  une ligne ou ouverture d'un menu contextuel).
- Plusieurs organisations (D-69) : `Session::org` est celle montrée ; tout travail pour une autre
  (réponse du serveur, synchronisation, rapport) passe par `app.in_org(clé, |app| …)`. Ne pas
  lire `s.org` pour un élément : `s.org_of(espace)`.
- Minuteries dans les essais e2e : `cx.executor().advance_clock(...)` puis `run_until_parked()`.
- Réseau : jamais d'appel bloquant sur le fil de l'interface ; `cx.background_spawn` (trait
  `AppContext` à importer par `gpui_kit::prelude::*`), puis application au coffre dans `update`.
  Dans les essais, appeler `org_sync` directement (le minuteur d'une seconde ne tourne pas).
- Une boîte de saisie demande la fenêtre : créée au rendu suivant (`ensure_org_inputs`), pas dans une
  tâche de fond.
- Empreinte d'un certificat : `fingerprint_of_hash` (le hash est déjà fait), pas `fingerprint`.
- Essai SFTP : il faut `openssh-server` et le dossier `/run/sshd` (sinon l'essai est sauté ; avec
  `CLEIS_REQUIRE_ALL=1`, comme sur la CI Linux, un essai sauté échoue).
- Menus : tout menu flottant doit être dans `deferred(...)` : la couche « clic ailleurs »
  (`ctx::outside`) est sous les menus différés et au-dessus du reste.
- Licences des archives : `python3 tools/licenses.py -o FICHIER cleis-app` (le serveur livré
  porte les siennes, `THIRD_PARTY_LICENSES.txt` de l'archive de Seamline).
- Essais qui lancent le vrai serveur (serveur hébergé, `tests/org.rs`) : `cargo build -p
  seamline-server` d'abord (binaire d'une dépendance, bâti dans `target/debug`).
- Disque plein : `target/debug/build/<crate>-<hash>/out` est lu à la compilation (ne jamais
  l'effacer, ni par `find … -mindepth 2`, cassé le 30/11/2026) ; libérer de la place en ôtant les
  exécutables d'essai anciens de `target/debug/deps` (`find target/debug/deps -maxdepth 1 -type f
  -perm -u+x -size +50M -mmin +60 -delete`), `target/debug/incremental`, ou `rm -rf target/debug`.
- Installateur Windows (D-75) : `makensis` existe aussi sous Linux (`apt install nsis`) ; essai
  local : `makensis -DVERSION=x -DSRC=dossier -DOUT=setup.exe packaging/windows/cleis.nsi`.
- Création d'un coffre (essais) : la clé de récupération s'affiche ensuite dans un dialogue qui
  couvre le centre : `w.click("recovery-key-done")` avant de cliquer ailleurs.
- Dossier partagé (D-78) : une opération est rejouée à sa date ; deux opérations à la même seconde
  se départagent par la clé du signataire : l'appli date les siennes après la dernière appliquée.
  Le registre des copies ouvertes est global au processus : sa clé est le dossier de la copie.
- Un `div` qui doit être trouvé par les essais (`window_has`, `w.click`) porte `.test_support()`,
  boîtes de dialogue comprises. Une page de réglages plus haute que la fenêtre : faire défiler au-dessus
  d'un élément visible (`settings_bottom(cx, h, "<id>")`) avant de cliquer en bas.
- Un clic sur un élément qui ne prend pas le clavier ne retire pas le focus d'un champ : pour « clic
  ailleurs », `on_mouse_down_out` (dossier nommé sur place).
- Les champs `Input` gardent le clic droit pour le menu du système : un menu à nous se pose par
  `capture_any_mouse_down` sur leur conteneur (champ mot de passe, D-82).
- Essais OneDrive / Google Drive (D-104) : `app.cloud_hosts = CloudHosts::stand_in(adresse)` vers le faux
  de `tests/cloud.rs` ; le navigateur doit répondre avant `run_until_parked` (l'exécuteur d'essai
  déroulerait l'attente jusqu'à son terme : `sign_in_with`).
- Essais de la connexion GitHub : `app.github_hosts` vers `fake_github()` (device flow, `/user`, dépôt) ;
  jamais github.com depuis un essai.
- `appshots.sh` lance `cargo build` sans les variables du disque : les exporter avant (sinon tout se
  recompile dans un autre profil).
- Barre du haut (fenêtre sans cadre) : sous Windows, tout contrôle posé dedans doit avoir
  `.occlude()`, sinon le clic part en déplacement de fenêtre.
- Accès à l'organisation (D-98) : `OrgSession::pin` est la carte demandée (`PinPrompt::with` : PIN,
  mot de passe, Hello ; `here` : vérifié par l'appli, dossier partagé ou Hello). Les essais e2e qui
  attendent une empreinte Argon2id (64 Mio) bouclent sur `run_until_parked` + court sommeil.
- Essais e2e : une boîte ne reçoit `Blur` / `Focus` que dans une fenêtre active :
  `w.activate_window()` avant de cliquer ailleurs (enregistrement en quittant une case, D-100).
- GitHub App (D-101) : un jeton ne voit que les dépôts où l'application est installée (404 sinon, comme
  un dépôt absent) ; `GET /user/installations` distingue « jamais installée ». Essais : `fake_github_app`
  (`GhApp` : création refusée, installation, jetons qui expirent) ; jamais github.com.
- Un `div` porteur d'un `group` / d'un `id` change de type avec `.test_support()` : rendre
  `impl IntoElement` plutôt que `Stateful<Div>`.
- Listes par dossier (D-105) : `refilter` groupe `visible` par dossier quand `folder_lines()` ; les
  essais qui lisent la liste dans un seul tri appellent `no_folder_lines`. Un `set_value` fait par
  l'appli n'émet pas `InputEvent::Change` : l'émettre (`cx.emit`) si la liste doit suivre.
- Disque : ne pas effacer `target/debug/build/*/out` à la main (compilation cassée : `rm -rf
  target/debug` puis tout refaire).
- Plusieurs emplacements (D-110) : le principal dans `SyncConfig` (`place`, `remote`, secret
  `secret_key()`), les copies dans `copies` (secret `copy_secret_key(id)`, copie locale
  `copy_cache`) ; ajouter un emplacement quand un principal existe en fait une copie.
- Essais de connexion OneDrive / Google : ne jamais `run_until_parked` entre le clic qui lance la
  connexion et la réponse du navigateur (`click_now`, `browser_refuses`, `browser_returns` de
  `tests/cloud.rs`).
- Voile d'un dialogue (`scrim`, confirmation…) : toujours `.occlude()`, sinon le clic sur un bouton
  du dialogue atteint aussi la ligne dessous (corrigé le 28/11/2026).
- Bouton montré au survol (`invisible()` + `group_hover`) : dans les essais, `w.hover(id de la
  ligne)` avant `w.click` (corbeille des sauvegardes, « … » des étiquettes de connexion).
- Roue chromatique (`screens/wheel.rs`) : `Wheel::target` (`WheelFor::Accent`, `NewLabel`,
  `Label(nom)`) ; seul l'accent s'applique en direct au thème.
- Code de l'appli propre au Mac (`#[cfg(target_os = "macos")]`) : l'appli entière ne se compile pas
  pour macOS ici (`ring` demande un SDK). Vérification : remplacer un moment ces `cfg` par
  `cfg(unix)` (et ajouter `raw-window-handle` aux dépendances), `cargo clippy -p cleis-app`, puis
  remettre les fichiers ; `cleis-autofill` se vérifie avec `--target aarch64-apple-darwin`.
- Mac : journal des remplissages dans `~/Library/Logs/Cleis/autofill.log` (D-126, sans valeurs) ;
  c'est lui qu'on lit pour comprendre un remplissage raté sur le Mac de l'utilisateur (dossier
  ouvert à la session par `device_request_folder_access`, puis `device_stage_files`).
- Mac, navigateurs Chromium : l'arbre d'Accessibilité s'obtient par `AXEnhancedUserInterface`
  (`AXManualAccessibility` ne vaut que pour Electron), laissé allumé (remis à zéro, Brave défait
  son arbre) ; l'arbre arrive 1 à 2 s après la demande : `settled_focus` attend jusqu'à
  `TREE_WAIT_MS` dans un navigateur (D-127, `macos_ax::open_tree`).
- Mac : une fenêtre de Cleis se ferme en deux temps (`cleis_autofill::retire_view`, puis
  `remove_window` 200 ms après), sinon AppKit plante sur un Mac à Touch Bar (D-117).
- Essais de l'Accessibilité (D-117) : `app.ax_needed` / `app.ax_allowed` remplacés ; Windows Hello
  par `opening::set_hello_stand_in` (D-118), remis à `None` en fin d'essai.
- Sortes d'enregistrements (D-148, D-149) : `records.kind` libre depuis la 0.3.0 ; celles qu'un
  serveur accepte et que l'appli reçoit : `cleis_core::RECORD_KINDS` (ajouter là une sorte
  nouvelle). Calendrier de l'organisation : `SpaceInfo::calendar`, sorti de `s.spaces` par
  `agenda_org::take_calendars` partout où `s.spaces` est rempli (sinon il apparaît dans le Vault).
- Calendrier : `screens::agenda::today()` (heure locale, chrono), jamais `entry::today_days()`
  (UTC) pour un jour affiché. Un samedi ou un dimanche, week-ends masqués : la semaine montrée est
  la suivante (`week_of`), et un nouvel élément va au premier jour montré.
- Calendrier, Ctrl+Z (D-150) : toute action qui change un événement ou une tâche appelle d'abord
  `remember(events, tasks)` (ou bâtit son `UndoStep`, comme `save_form`) ; sinon elle ne s'annule pas.
- Dossier partagé supprimé (D-98) : seule `deleted.json` reste ; le registre `folder_org` a pour clé le
  chemin de la copie (`replica_dir(...).display()`), pas la clé de l'organisation.
- Pages de la Library (D-151) : documents Loro ; tout changement passe par `app.lib_change(page,
  |doc| …)` (auteur, date, cache `Node::refresh`, enregistrement). Ne jamais remplacer une page
  par une copie reçue : `doc.merge(bytes)` ; la copie écartée par une synchronisation attend dans
  la table `merges` (`Vault::take_merges`). `map.ensure_mergeable_*` pour un conteneur sous une
  clé (jamais `insert_container` sur une clé de map).
- Éditeur de blocs (D-153) : la boîte tient le texte affiché, `Editing::rich` ses styles ; ne
  jamais y mettre `b.text` (le texte avec ses marques) : `Rich::from_source`, puis `rich.text()` ;
  les positions passées à `edit_block` sont dans le texte affiché. Tout changement de style passe
  par `apply_mark` (décorations + `to_source`). Emoji : `design/tools/emoji_words.py` régénère
  `emoji_words.rs` (CLDR) ; catalogue par le crate `emojis`.
- Formulaire Task ouvert depuis la Library (D-154) : `page_task_form` (jour et durée exigés,
  `WorkForm::page`, `link_block`) ; dans les essais, régler `f.day` / `f.duration` puis
  `form-save`. Sections repliées : `Preferences::folded_sections` (clés `sp-…`, `org-…`,
  `lib-sec-…`).
- Library, Ctrl+Z (D-155) : `lib_change` fait un pas d'annulation à lui (déplacer, copier,
  supprimer…) ; la frappe passe par `lib_type` (groupée à 900 ms). Ne pas appeler
  `lib_change` à chaque lettre (sinon une lettre par Ctrl+Z).
- Éditeur de blocs (D-155) : la boîte est `Size::XSmall` tirée de `EDIT_INSET` (gpui-component
  garde ses marges internes malgré `p_0`) ; les actions capturées par le bloc en saisie vérifient
  `box_focused` (la boîte de lien de la barre est dans son sous-arbre). Sélection de blocs :
  `blocks_selected` (ids), `selected_in` ; mentions : `SlashMode::Mention`, `Slash::from`,
  liens `cleis:<cible>`.
- Animations (D-156) : un menu flottant passe par `ui::drop_in` (élément `Styled` ; pas
  autour d'un `anchored` ni d'un enfant `absolute` enveloppé dans un autre `div`, qui
  mesurerait 0 px) ; une chose qui change de place glisse par `Flip::item(clé, place, el)` dans
  une `Flip::area`. Calendrier sur petit écran : `agenda::fit` (barre latérale, panneau posé
  sur les jours) ; `Session::win_w` donne la largeur de la fenêtre au rendu.
- Essais de l'éditeur de blocs : après Entrée (bloc coupé, nouvelle boîte), taper dans un `act`
  suivant ; une table plus large que la fenêtre d'essai : cliquer ses valeurs sur la page de la
  ligne. `.test_support()` sur les menus (`lib-slash`, `lib-options`, colonnes de cartes).
- Fichiers de la Library (D-157) : contenu en morceaux `blob` (`Vault::put_sealed_blob`,
  `sealed_blob`, `purge_blobs`, `BlobKey` pour sceller en fond) ; lecture : `sealed_of` sur le fil
  de l'interface (le coffre y vit), `open_sealed` (déchiffre et vérifie le SHA-256) en fond, jamais
  `read_plain` pour un gros fichier. Échap ferme le lecteur par `close_top` (avant la Library).
  Icônes : ajouter un nom dans `design/maquettes/js/icons.js` puis `python3
  design/tools/icons.py` (une SVG posée à la main dans `assets/icons` n'est pas chargée).
- GPUI (D-158) : `.hover(...)` ne se met à jour d'une image à l'autre que sur un élément qui a un
  `.id(...)` (sinon il attend qu'autre chose redessine). Un `menu_box` est `absolute` : passé à
  `popup_below`, le rendre `.relative()` (sinon mesuré 0 px, il pend à droite du bouton).
- Tab dans une boîte de saisie : c'est l'action `IndentInline` (Maj+Tab `OutdentInline`) de
  gpui-component, résolue avant les `on_key_down` : la prendre par `capture_action`.
- Fichiers d'une page (D-158) : `library::files_follow(s, page)` met à la corbeille les fichiers
  sans bloc ; tout changement de page passe par `lib_edit` qui l'appelle. Dépôt à la position :
  `Files::drop_at` (posé par `on_drag_move::<ExternalPaths>` des blocs).
- Dossiers médias (D-159) : `Meta::media` (genre) et `Meta::as_list` (vue) sont deux choses ;
  le bloc `BlockKind::Folder` parcourt ses sous-dossiers par `Files::browsing` (id du bloc →
  dossier), sans changer de page. Dans l'interface, `NodeKind::Folder` non médias = « Collection ».
- Champs d'un contact (D-252, types retirés) : un champ est une colonne des contacts ;
  `contact_field_named` réutilise une colonne du même nom (cachée dans la liste si nouvelle). La
  fiche montre `contact_fields::shown_fields` (champs remplis + `ContactsUi::added_fields`, remis
  à zéro à l'ouverture d'un autre contact) ; tout enregistrement d'un contact écrit
  `field_defs` (`column::field_defs_of`), relus par `contact_fields::load_shared`
  (`adopt_field_defs`). `retire_types` (ouverture, rechargement) reprend une fois les anciens
  types ; `ctype` reste accepté par le serveur. Essai : `show_contact_field` avant de taper
  dans un champ vide. Un menu flottant sans id ne prend pas `.test_support()` (panique « requires an existing
  ElementId ») ; la fiche est plus haute que la fenêtre d'essai : `w.scroll("contact-body", …)`.
- `.test_support()` change le type de l'élément dans les essais : une fermeture qui reçoit un
  élément déjà passé par `.test_support()` ne compile qu'hors essais ; l'appeler dans la fermeture
  (raccourcis des contacts, D-160).
- Panneaux (D-160) : `ui::resizable(el, PanelDrag { key, right, min, max })` et
  `ui::panel_width(s, key, défaut)` ; la largeur glissée vit dans `Session::panel_drag`, gardée au
  lâcher (`end_panel_resize`, rendu de `main`).
- GPUI : deux éléments de même id avec `on_hover` se répondent sans fin (essai qui tourne à
  100 % ; tête et corps d'un jour du calendrier avaient `drop-{day}` : `drop_head` a son id).
  Un bouton qui ouvre un menu dans une carte qui ferme ses menus au clic : `cx.stop_propagation()`.
- Ctrl+Z du Vault et des Contacts (D-161) : toute action qui change un élément ou un contact
  appelle d'abord `s.remember_entries(&ids)` / `s.remember_contacts(&ids)` (l'état d'avant :
  absent, vivant, à la corbeille) ; quand l'élément est déjà emprunté (inspecteur),
  `crate::app::push_step(&mut s.undo_records, &mut s.redo_records, …)` ; une suppression
  définitive appelle `s.forget_records()`.
- Surlignage qui glisse (D-161) : `ui::slide_seg` (options `seg_option`), `ui::slide_under` (boîte
  faite à la main, `p(2)` + `border_1`, options sans fond propre), `ui::slide_layer` (autre
  retrait, autre couleur). Ils mesurent leurs enfants à l'image précédente
  (`on_children_prepainted`) : la première image n'a pas de surlignage (rafraîchie aussitôt).
  Une option qui garde `bg(accent_soft)` quand elle est choisie double le surlignage.
- Agendas extérieurs (D-163) : un événement lu porte `outside` (`OutsideRef`) ; son id est
  `outlook::event_id(agenda, id)` ; il part vers Outlook quand `fingerprint(e) != seen`. Essais :
  `app.ics_stand_in` (texte d'un lien), `outlook_url` + faux Graph de `tests/cloud.rs` ; la démo
  date ses liens de 10 min pour ne jamais joindre le réseau.
- Comptes (D-165) : `Provider` (Microsoft, Google) ; jeton `outlook:<adresse>` ou
  `gcal:<adresse>` ; `read_accounts` (alias `read_outlook`) lit tous les comptes ;
  `outside_answers` porte (clé d'agenda, id, réponse). Essais Google : faux Calendar API de
  `tests/cloud.rs` (`/calendar/v3/...`), `account_browser(cx, app, scope)`. Couleur d'un
  agenda : `outside::cal_hue` / `hue_of` (jamais `hue(c.colour)` seul : `own` passe avant).
  From Cleis : replié sauf si `folded_sections` contient `cal-sec-cleis-open`.
- Annulation de la Library (D-162) : `undo_order` / `redo_order` donnent l'ordre des pages
  changées ; un changement qui ne passe pas par `lib_edit` n'est pas dans Ctrl+Z.
- Champs Relation / Rollup (D-164) : un rollup est calculé au rendu (`lib_table::rollup_text`),
  jamais enregistré. La barre des lignes cochées est posée par `table_page` / `embedded`, hors
  de la zone qui défile de côté (pas par `grid`).
- Pas de corbeille dans le calendrier (D-166, remplace D-161) : `delete_work` efface
  (`purge_event` / `purge_task`) ; Ctrl+Z remet l'enregistrement (`remember` avant). Seul un
  événement d'un compte (Outlook, Google) déjà connu de lui va, caché, dans `trash_events`, le
  temps que sa suppression parte ; `agenda_org::reload` efface le reste de la corbeille de 0.3.1.
  Volet du bas d'une barre latérale : `ui::panel_head` (flèche haut / bas).
- Panneaux qui sortent (D-169) : fermer un panneau passe par `mark_leaving(clé, cx)` puis
  `ui::side_out(clé, s.leaving(...), droite, largeur, el)` au rendu ; dans les essais,
  `advance_clock(400 ms)` avant de chercher ce qui est derrière. Un bouton qui ouvre un menu
  vérifie `just_closed(clé)` (sinon la couche « clic ailleurs » ferme et le bouton rouvre).
- Connexion Microsoft / Google (D-170) : `start_cloud` montre la boîte, le navigateur s'ouvre par
  `cloud-continue` (`start_cloud_with(c, custom, calendar, …)`) ; essais : `sign_in_ticking`.
  Places (D-170) : `Vault::sync_with_leaving` / `copy_to_leaving` avec le `Kept` de la place
  (`KEPT_GROUPS`) ; ne jamais appeler `sync_with` seul pour une place (le choix serait perdu).
- Blocs D-171 : colonnes dans `Block::tabs` (`BlockKind::has_tabs`) ; copie synchronisée
  `target = block:<page>/<bloc>`, rendue avec la page de l'original (`list(s, src, …)`) ;
  PDF / Markdown passent par `lib_blocks::with_synced`. Signet : `app.web_stand_in` dans les
  essais (jamais le réseau). Boutons de survol : dans la zone du groupe, sans se recouvrir
  (deux `on_click` superposés partent tous les deux).
- Sous-sections des réglages (D-176) : `ui::section` prend une place et `section_title` la nomme
  pendant le rendu d'une page (`ui::subs`, commencé par `main.rs` avant la carte Updates) ; une
  carte sans `section_title` n'est pas listée. Essais : `w.click("sub-<titre>")` fait défiler
  jusqu'à la carte ; `ui::subs::flashing()` donne la carte entourée.
- Appareils (D-176) : chaque ordinateur écrit sa ligne `device` au plus une fois par heure
  (`note_device`) ; son id est dans `<coffre>.device`, jamais dans le coffre.
- Collage unique (D-177) : `cleis_autofill::copy_once` (Windows, macOS) ; ailleurs, et quand
  `no_shortcuts` est mis (essais, démo), la copie ordinaire.
- NAS (D-174) : essais contre `fake_webdav` de `tests/cloud.rs` (TLS rcgen, Basic, ETag) ;
  jamais un vrai serveur.
- Entrée de menu qui allume ou éteint (D-180) : `toggle_item` + `toggle` de `screens/ctx.rs` (case
  `ui::tick_box`, menu laissé ouvert) ; `check_item` + `act` pour un choix parmi plusieurs.
- Commentaires d'une page (D-180) : affichés par le bloc `Comments` (`library::has_comments_block`) ;
  en pied seulement pour une page commentée sans ce bloc.
- Tables du Vault et des Contacts (D-183) : `ui::col_sized` ne descend pas sous `col_min`, la
  table défile de côté dans `ui::table_x` (poignée `s.scrolls.handle("vault-x")`) ; une
  colonne qui ne doit jamais être coupée : `keeps_width` (main.rs).
- Export d'une page (D-183) : `blocks_markdown_with(blocks, &|b| lib_blocks::export_lines(s,
  page, b))` ; un bloc sans texte nouveau se décrit dans `export_lines` (Markdown, copie, PDF).
- Ce que « / » crée (D-183) : noté dans `LibraryUi::made_from`, suivi par `made_follow` après
  chaque Ctrl+Z / Ctrl+Y ; un nouveau « / » qui crée une page passe par `np.embed`.
- Glissements (D-183) : `Flip::item` (ligne pleine largeur), `item_inline` (onglet), `area` /
  `fitted` (conteneur) ; un instance par zone (`agenda.month_flip`, `team_flip`,
  `Session::side_flip`, `library.flip`). Une largeur qui change : `move_to` + `Moves::track`.
- Pluriels : `i18n::plural(n, "{} contact", "{} contacts")` (jamais « item(s) »). Un contact
  ouvert depuis ailleurs : `show_contact`. Mode démo connu partout : `org_move::shown()`.
- Menus à saisie (D-184) : `ui::KeyNav` (`s.nav`) — au rendu `begin(clé)` puis `line(enfant, act)`
  par ligne ; la boîte passe par `key_nav(el, cx)` (Haut / Bas) et l'Entrée de sa recherche par
  `nav_enter` ; `reset` à la fermeture. La liste qui défile : `track_scroll(&s.nav.scroll)`.
- Rectangle de sélection (D-184) : `marquee::begin(zone)` au rendu, `marquee::mark(zone, clé)` dans
  chaque élément (parent `relative`), `marquee::area(s, el, zone, t, pick, cx)` sur le conteneur ;
  le clic qui finit un rectangle : `marquee::just_drawn`.
- Corbeilles (D-184) : `trash::common` + `TrashLine` ; Restore / Delete au survol (essais :
  `w.hover(row_id)` avant le clic). Health et Activity : `ui::tool_frame`.
- Organisation déplacée (D-185) : l'ancien serveur garde `meta moved_to` (`App::moved`) et répond
  `410 moved` à tout sauf `/v1/hello` et `/v1/moved` ; l'appli suit par `Outcome::Moved`. Une
  copie remise par `seamline-server restore` efface `moved_to`. Wizard : `move_continue`,
  `move_copy`, `move_switch` (`screens/org_move.rs`).
- Kit d'urgence (D-186) : `kit::Kit` rempli par `sync::kit_of` ; la clé de récupération n'y
  est que passée par la boîte qui vient de la montrer (`save_emergency_kit(Some(clé))`).
  Regarder le PDF : `CLEIS_KIT_OUT=dossier cargo test -p cleis-app --lib kit::` puis
  `pdftoppm`.
- Library (D-186) : un aperçu passe par `lib_files::thumb` (réduit, trois à la fois) ; une
  liste de fichiers prend `uses_index` une fois ; l'arbre lit `kids_of` (index du dessin de la
  barre latérale), jamais `children` par ligne.
- Envoi du serveur (D-187) : `App::config()` (copie) et `App::set_sending` (réécrit le fichier,
  applique) ; jamais `App::settings` en écriture ailleurs. Côté appli : `screens/sending.rs`
  (`SendingUi`, cases créées et remplies au dessin par `ensure_sending` ; plus que Google /
  Microsoft, e-mail retiré D-195). Capture de toute la page : `SIZE=1440x1900 ONLY=server-dark`.
- Choix exclusif (`segmented`, `slide_seg`) : jamais de `.w(...)` sur lui ni sur ce qui
  l'enveloppe, le poser dans un `div().flex()` (un parent bloc étire son fond sous les options ;
  relevé deux fois, charte § 6). Relire chaque capture pour un fond plus large que son contenu.
- Sections qui se replient (D-190) : `ui::fold_section(s, clé, replié, contenu)` ; le clic marque
  `mark_leaving("unfold-<clé>")` ou `("fold-<clé>")` (`ui::panel_head` le fait avec son id,
  `sidebar::fold_icon` avec sa clé) : sans marque, rien ne s'anime (une section redessinée
  ailleurs reste immobile). Jamais `with_animation` d'ouverture à id fixe sur un volet.
  Essais : cliquer dans une section qu'on vient de dérouler demande d'abord
  `advance_clock(400 ms)` + `run_until_parked` (sinon la hauteur animée, en temps réel, coupe les
  lignes et le clic tombe à côté).
- Publier mon calendrier (D-191) : l'organisation qui sert le lien est
  `outside::publish_server(s)` (choisie à l'allumage, `Publish::org`), jamais `s.org` ; l'envoi
  passe par `in_org`. Sommaire des réglages : `go_to_page` marque la page quittée et la page
  choisie ; une section aux lignes de hauteur fixe donne sa hauteur par `ui::fold_height_hint`.
- Tri par en-tête (D-191) : `ctx::sorted_vault(prefs)` donne la colonne et le sens montrés ;
  une colonne nouvelle se trie par `SortKey::of` (cas à part dans `entry_key`, `contact_key`).
- Mise à jour sur Mac (D-189) : `update::replace_app` (image disque, `ditto`, script d'échange) ;
  `verify(paquet, sommes, nom)` lit la ligne du fichier dans `SHA256SUMS`.
- Mises à jour en direct (D-192) : le serveur lève `App::changes` après chaque POST d'écriture
  (route de lecture nouvelle : l'ajouter à `reads_only`) ; l'appli attend par `org_live`
  (jamais en démo ni avec `no_shortcuts`). Un changement de membre s'affiche par
  `org::apply_change` avant la réponse.
- Déplacer (D-192) : `move_entries` / `move_contacts` (un Ctrl+Z, éléments d'organisation
  recréés avec un nouvel id) ; un glisser porte `more` (la sélection) ; `Session::picked_with`.
- Accessibilité du Mac (D-192) : `watch_accessibility` (3 s, 5 min) après Allow, l'interrupteur
  ou un démarrage sans permission ; `Autofill::ax_off` = éteint par Cleis, rallumé seul. Essais :
  `ax_allowed` remplacé, `advance_clock(3 s)`.
- Autres ordinateurs d'un membre (D-193) : le serveur garde la clé de chaque ordinateur dans
  `member_keys` et ses copies dans `key_access` / `key_admin` / `key_super` ; `Caller::key` dit
  avec quelle clé la session a été ouverte ; une `Wrap` porte `key` (le `Pending::account_public`).
  Toute requête qui donne ou retire une clé à un membre pense à ses autres ordinateurs.
- Invitation (maquette 58a) : les espaces non réservés sont cochés d'office ; un essai qui clique
  `inv-sp-…` les décoche.
- Dossier des données (D-199) : dialogue dessiné par `app.rs` hors de la vue principale ; il a
  son propre `FocusHandle` (`Browse::focus`) pour Échap. Fermé, `Browse` reste (`shown = false`)
  et garde les dossiers créés. Démo et essais : machine fictive (`fake_disks`, `fake_tree`),
  `--menu data-place`. Le formulaire de création n'existe qu'au premier dessin :
  `ensure_org_inputs` avant de le remplir (démo).
- Adresses du serveur (D-200) : `Membership::address` = celle en usage (la dernière qui a
  répondu), `addresses` (données par le serveur), `mine` (ajoutées ici) ; `Membership::others`
  dans l'ordre d'essai. Le changement d'adresse arrive par `Outcome::Done` (`conn.client.address`)
  et s'enregistre après la fin de l'emprunt de `o` (`keep_members`). Démo : `--menu
  addresses-menu`. Essai : `server_reached_at_another_address` (127.0.0.1:1 ne répond pas).
- Parties verrouillées (D-201) : `Session::part_on(partie)` / `hides(partie, espace)` ; tout
  verrouillage passe par `lock_by(bouton, …)` ; une liste nouvelle d'éléments, contacts, pages ou
  événements filtre `hides`. Un remplissage ou une copie d'un élément verrouillé passe par
  `ask_part` (`PartWait`, `part_asking` : la carte n'est alors que dans le dialogue). Démo :
  `--menu parts`, `parts-locked` ; essai : `some_parts_lock`.
- Calendrier seul (D-203) : `AgendaUi::solo` (`Solo::Mine`, `Team`, `Person`, `Outside`),
  filtré dans `agenda::shown` ; un clic sur la ligne : `calendar_solo`, la case : `agenda::tick`
  (id `…-tick-…`, `out-tick-<clé>`, `person-tick-<id>`). Nouveau formulaire : organisation
  montrée, `None` (My calendar) si `Solo::Mine`. Fin d'une tâche : `WorkForm::until`,
  `picking_end` (`form_date` rend vrai tant que le menu reste ouvert). Démo : `--menu
  task-range`, `mine-alone`.
- Texte d'un PDF (D-202) : `pdf_text.rs` (périphérique hayro qui garde les glyphes, lignes,
  `find`, `word`, `line`) ; lu après les pages et rangé par `Content::PdfText` dans
  `Viewer::pdf` (`screens/pdf_view.rs` : sélection, Find, menu) ; Ctrl+C / Ctrl+A passent par la
  touche de `main.rs`. Démo : `--lib viewer-pdf-text` ; essai : `pdf_text_found_selected_and_copied`.
- Vue code et rendu (D-202) : `screens/code_view.rs` ; la boîte du code (`EditorState` de
  gpui-component, surligneur syntect par la fonction `syntect` de gpui-kit) se crée au dessin
  (`ensure_viewer_code`, appelé par `main.rs`) ; `code_shown(v, ext)` dit si le code est montré ;
  langage, fins de ligne et retrait : `cleis_core::code`. Démo : `--lib viewer-md`,
  `viewer-code`, `viewer-edit-md` ; essai : `text_files_rendered_coded_and_edited`.
- Liens d'une page (D-202, 64i) : carte d'une page web lue par `read_web_card` (une fois par
  session, `LibraryUi::web`), montrée au survol par `web_card::CardView` ; essais :
  `app.web_stand_in` (jamais le réseau), la démo ne lit rien. Aspect d'un signet : `color`
  (`bookmark_look`), `bookmark_show` (clic droit › Show as) ; démo `--lib bookmark-menu`,
  `bookmark-text`.
- Word dans Cleis (D-202, 64g) : `cleis_core::office::docx` (`Docx::read`, `blocks`, chemins
  `Path` bloc / ligne / cellule / bloc, `para`, `write_para`, `ensure_style`, `ensure_list`,
  `image_para`, `new_table`) ; `screens/word_view.rs` (`WordDoc` dans `Content::Word`,
  `WordUi` dans `Viewer::word`) : la boîte suit `Rich` comme la Library, écrite dans le document
  par `word_commit` (sortie, Entrée, style), enregistrée 1,2 s après (`word_edited`, essais :
  `advance_clock(1500 ms)`). Annuler : document entier par `word_remember` (une fois par
  paragraphe ouvert). Démo `--lib viewer-word` ; essai `word_document_edited_and_saved`.
- PowerPoint dans Cleis (D-202, 64h) : `cleis_core::office::pptx` (`Deck::read`, `shapes(i)`
  → `Shape::at` = rang dans `p:spTree` pour toute modification, `back`, `set_text`, `set_place`,
  `set_cell`, `add_*`, `new_slide`, `duplicate`, `set_hidden`, `move_slide`, `remove_slide`,
  `notes` / `set_notes`, `sample` pour les essais et la démo) ; `screens/slide_view.rs`
  (`DeckDoc` dans `Content::Slides`, dessin mis en cache par `refresh` après chaque changement ;
  `DeckUi` dans `Viewer::deck`). Toute modification passe par `deck_change` (Ctrl+Z, `refresh`,
  enregistrement 1,2 s après). Glisser une forme : `deck_grab` + `ShapeDrag`, lâcher repéré par
  `main.rs` (`end_deck_move`). Présenter : `deferred` + `anchored` sur toute la fenêtre
  (`deck-show`), focus pris par `ensure_deck`. Démo `--lib viewer-deck`, `viewer-deck-edit`,
  `viewer-present` ; essai `deck_edited_presented_and_saved`.
- Lecteur de la Library (D-194) : fenêtre par défaut (`viewer-window`), `Viewer::full` pour tout
  l'écran ; tout ce qui ne doit pas fermer le lecteur au clic arrête la propagation. Une seule mise
  en page : `viewer-window` existe dans les deux états, sa taille suit un ressort
  (`with_spring("viewer-morph")`, id fixe : les défilements internes sont gardés) vers la zone
  mesurée (`VIEW_AREA`) ; essais : `advance_clock(600 ms)` avant de lire sa taille. Fermeture :
  `Files::closing` s'efface en fondu, sauf avec `no_shortcuts` (essais, démo : fermé aussitôt).
- Lecteur (D-202, 64d/64e) : `screens/media_view.rs` (`MediaDoc` dans `Content::Media`, un son
  qui continue dans `Files::playing`) ; l'image arrive par `ensure_media` (appelé par `main.rs` :
  `RenderImage` neuve, l'ancienne rendue par `drop_image`, image suivante demandée tant que ça
  joue). Racine du film et du son en `absolute().inset_0()` (la zone du lecteur n'a pas une hauteur
  définie pour un enfant à 100 % ; jamais `.relative()` après, il défait `absolute`). Touches par
  `library_key` → `media_key` (focus `main_focus`). Essais et démo : `Clock::Manual`, temps
  avancé par `player.advance(s)` puis `caught_up()`. Démo : `--lib viewer-video`,
  `viewer-video-menu`, `viewer-video-ctx`, `viewer-video-bare`, `viewer-audio`, `media-mini` ;
  essai `media_played_from_the_library`. Profil dev : `opt-level = 3` pour les crates craft et
  `cleis-media` (sinon le décodage est trop lent).
- Corps du lecteur (D-204) : posé dans `div().absolute().inset_0()` puis un `size_full` centré
  (glissement par `tab_in` selon `Files::came`, fondu `vc-<fichier>-<lu>`) : un corps en
  `size_full` y a une taille définie. Anneau de la bande : `move_to("viewer-ring")`, vignettes de
  96 px + 8 d'écart.
- Bande du lecteur (D-205) : `Files::strip` (`StripUi` : `shown`, `peek`, `arrow` en `Glide`,
  lus au dessin ; `ensure_strip` demande les images tant que ça bouge) ; réglage
  `LibraryPrefs::no_strip` par `strip_set`. Essais : `viewer-strip-hide`, `viewer-strip-zone`
  (`w.hover`), `viewer-strip-show`, `advance_clock(1100 ms)` puis `viewer-strip-peek`,
  `viewer-strip-keep`. Démo `--lib viewer-strip-off`, `viewer-strip-peek`.
- Zone qui défile dans une page (D-205) : `ui::scroll_first(parent, poignée)` sur un parent de
  la zone (la zone écoute avant lui) ; GPUI ne s'arrête pas seul à la zone survolée.
- Espaces réservés (D-207) : `owner_of` (serveur) = le propriétaire s'il est encore Super Admin
  et membre ; `guard_reserved` refuse tout autre que lui (tout Super Admin quand `None`). Tout
  chemin qui retire un Super Admin (rôle, transfert, `drop_access`) remet `spaces.owner` à NULL.
  Côté appli : clé d'un espace sans propriétaire par `key_via_escrow` ; les clés d'un réservé ne
  partent que pour un `granted_by` permis (`may_give_reserved`). `SpaceView` construit ailleurs
  (démo) : `owner`, `escrowed`, `escrow`.
- Effacer une place (D-208) : `remote::erase` / `erase_folder` ; démo `--menu erase-place`,
  `space-members-reserved`.
- Dossiers de Cleis (D-209) : toujours `crate::folders::{data_dir, local_dir, appearance_file}`,
  jamais `ProjectDirs` ailleurs (l'ancien emplacement ne sert qu'à `folders::old`). Le
  déplacement (`folders::migrate`) se fait dans `main` après la prise du verrou, avant tout ;
  essais : `folders::tests` (dossiers temporaires).
- Emplacement du coffre (D-211) : `folders::location()` / `save_location` (`location.json`),
  jamais écrit par les essais ni la démo (`no_shortcuts`, `demo`) ; déplacement au démarrage
  par `folders::move_vault`, demandé par `move_vault_and_restart` (`--restarted` attend la fin
  de l'ancienne copie). Premier lancement : `Welcome::custom_place` / `place`, essais
  `set_vault_place`.
- Dossier média d'une page (D-205) : tout changement de page passe par `lib_edit`, qui appelle
  `folders_follow(s, page, &avant)` (blocs Folder avant / après) ; `trash_page` retire les blocs
  qui montrent l'élément, `restore_page` en remet un. L'arbre (`kids_of`) saute le contenu des
  dossiers médias et les dossiers qu'une page montre.
- Heures de Week / Day (D-213) : `CalendarPrefs::hours` (éteint par défaut) ; `hour_grid`
  (`cal-hours`), `hour_column` (`hours-<jour>`), bande sans heure `cal-untimed` (cellules
  `drop-<jour>` toujours là) ; balayage `hour_drag` → `hour_pick` (`hour_menu`) ; un lâcher
  pose `drop_minute`. Essais : `click_with_options` (décalage, `with_count(2)`) dans
  `hours-<jour>` ; démo `--cal week-hours|day-hours`, `--menu cal-filter|hours-swept`. Le
  filtre (`cal-filter`, survol) : `cal-filter-weekends`, `-hours`, `-tasks`
  (`CalendarPrefs::no_tasks`, appliqué dans `shown()` et la vue Team).
- Pas de calendrier local (D-214) : `CalendarPrefs::no_local` (mis par `create_vault`) ;
  `agenda::can_write(s, kind)`, `no_calendar(s)` (vue `cal-none`), `connect_menu` ;
  menus `CtxTarget::CalSidebar` (`cal-add`, clic droit `cal-side-wrap`, sous-menu
  `Sub::Connect`) et `CalMine` (`cx-mine-delete` → `ConfirmAction::DeleteLocalCalendar`,
  `delete_local_calendar`). Démo `--menu cal-none|cal-none-connect|ctx-cal-sidebar|
  ctx-cal-mine|delete-local` (avec `--no-org` pour la vue vide).
- Changer de calendrier (D-215) : `agenda::move_targets`, `target_of`, `MoveTarget`,
  `move_work_to` (nouvel id, `UndoStep` à la main) ; menu `Sub::MoveCal` de `work_menu`
  (`cx-work-cal`, `cx-cal-to-<clé>`). Démo `--menu ctx-cal-card` (menu loin du centre : le
  pointeur de Xvfb au milieu ferme un sous-menu).
- Tâches vers les comptes (D-216) : `OutsideCal::tasks`, `Task::outside` ; `outlook::tasks_calendar`,
  `task_event` (id = celui de la tâche), `task_copy_gone` (appelé par toute suppression de tâche) ;
  `apply` saute les copies. Essai : fin de `outlook_calendars_read_and_written` (`set-out-tasks-<clé>`).
- Pages HTML (D-219) : crate `cleis-webview` (`Page::new/place/show`, `supported()` faux sous
  Linux) ; `code_view::web_body` mesure la zone (`Files::web_place`, `web_drawn`),
  `ensure_viewer_web` (appelé par `main.rs`) fait, place, cache la vue web ; sans elle
  `html_static`. Vérifier le crate : `cargo clippy -p cleis-webview --target
  x86_64-pc-windows-msvc` (le Mac ne se vérifie que sur l'iMac). Démo `--lib viewer-html`,
  `viewer-html-code` ; aperçu en page : `preview_text`.
- CI Windows (D-221) : runner auto-hébergé du PC (`[self-hosted, Windows, X64]`) ; ne jamais
  ajouter de déclencheur `pull_request` (ou `pull_request_target`) à un workflow qui l'emploie
  (dépôt public). PC éteint : le job attend. Éviter de pousser pendant un `release.ps1` (même
  machine).
- Vue web (D-222) : jamais `Page::new` pendant un dessin (WebView2 fait tourner les messages :
  arrêt net sous Windows) ; une tâche avec `cleis_webview::Parent::of(window)`,
  `Files::web_making`. Plantage d'une version : `crash.log` dans `folders::local_dir()`.
- Rôles (D-223) : afficher `Role::label()`, proposer `Role::offered()` ; l'ancien `ADMIN` reste
  dans la liste du serveur ; `promote_old_admins` (une fois par membre, `Session::promoted`).
- Essais qui verrouillent tout Cleis : `whole_lock(cx, &app)` avant Ctrl+L (Tabs par défaut,
  D-224).
- Heures balayées (D-229) : `agenda::swept(a, b)` donne les heures entières ; les cases teintées
  `hour-lit-<jour>-<heure>` sont sous les cartes. Suppr / Retour arrière dans l'arbre de la
  Library : `LibraryUi::tree_aimed` (remis à faux par `edit_block` et un clic dans la page).
- Coins arrondis (D-230) : GPUI coupe les enfants en rectangle ; une barre de couleur au bord d'une
  carte : `ui::left_bar` ; un cadre arrondi que ses enfants touchent : `ui::corner_caps` en dernier
  enfant. Mode Tabs : clé de démarrage `opening::keep_start` (jamais en démo ni en essai).
- Préférences (D-225) : `Vault::set_preferences(&mut p)` date chaque réglage changé ;
  `sync::reload` fusionne (`Preferences::merged`) et écrit par `put_preferences`. Un réglage
  propre à cet ordinateur ne va pas dans `Preferences`.
- Onglets verrouillés par l'organisation (D-231) : `AccessRule::locks(partie)` côté règle,
  `OrgSession::closes(partie)` côté appli (jamais `pin.is_some()` seul pour cacher une partie) ;
  `Session::hides` le fait pour un espace d'organisation. Carte d'accès dans Library / Calendar :
  `Session::org_card` + `org::pin_shown`. Essai : `organization_locks_its_tabs` (installer
  `demo::org(s)` après `demo_open`, qui n'a pas d'organisation).
- Journal de mise à jour du serveur (D-231) : lignes de l'appli en anglais (les étapes du volet
  les repèrent), `SendingUi::panel` / `log` ; démo `--menu update-log|update-done|update-failed`.
- Remplir avec Cleis verrouillé (D-232) : `open_fill_popup(fg, Some(raccourci))` (tout verrouillé)
  ou `ask_part` (onglets) ; la petite fenêtre a son propre champ (`ensure_whole_boxes`) ; jamais
  `show_main` pour un remplissage. Essais : `locked_fill_asks_in_a_small_window`, `some_parts_lock`
  (fenêtre par `fill_popup.handle`, `downcast::<Root>()`). Démo : `--fill-locked`.
- Menus d'un tableau (D-232) : `open_table_ctx(TableCtx, TableAt, position)` ; une puce
  d'étiquette a son propre clic droit (`label_chip`, id `lib-label-<ligne>-<champ>-<option>`) :
  dans les essais, viser une valeur sans puce (une date) pour le menu de la valeur. Démo `--lib
  social-label|social-cell|social-void|social-filter|social-wrap|social-month`.
- Vues : `View::off` (masquée), `View::wrap` ; tout nouvel onglet se compte parmi les visibles
  (`shown_views` dans `toolbar`). Vues par mois d'un planning : `follow_month_views`.
- Listes longues (D-233) : table et cartes des Contacts en `uniform_list` (`Scrolls::contacts`,
  `Scrolls::cards`, une ligne = `contact_row` ; carte de hauteur fixe `CARD_H`) ; jamais une
  boucle qui dessine tous les contacts. `contacts::duplicates(s)` est gardé dans
  `Session::dups_seen` (clé : id et `updated` de chaque contact) : un changement de contact doit
  toucher `updated`.
- Windows Hello absent (D-233) : `opening::hello_check` passe par
  `cleis_autofill::unlock::account_password_check` (boîte de Windows + `LogonUserW`) ;
  `opening::hello_by_password()` change le libellé. Ne se vérifie que sur un vrai PC.
- Shared sync (D-236) : une organisation en dossier partagé plus `shared_sync::Shared` (réglage
  `shared_sync:<clé>`) ; `shared_follow` tourne avant chaque synchro (`org_run`) sur
  l'organisation montrée : tout essai passe par `org_sync`. Le pair d'un élément :
  `shared_sync::pair(id, org)` (jamais de table). Place par compte : `SftpSecret::place` +
  `folder_store::store_of` (jamais `store_for` seul) ; faux serveurs : `:/children` (Graph),
  `pageSize` (Drive). Démo `--menu shared-new|shared-form`.
- Boîte mail des contacts (D-237) : `cleis_core::mailbox` (conversions Graph / People, `plan`),
  `crate::mailbox` (réseau, `mailbox_sync`, `mailbox_due`), page `screens/org_contacts.rs`
  (`ORG_CONTACTS`). Enregistrement `mbox` dans l'espace `SpaceInfo::admin` (Standard, jamais
  listé : `OrgSession::hidden`). Essai : `organization_contacts_in_a_mailbox` (organisation en
  dossier partagé, faux Graph : `ofolders` / `ocontacts`, `/me/contacts` réservé à 66f tant qu'aucun
  dossier n'existe). Démo `--page org-contacts --menu mailbox|mailbox-connect`.
- Shared sync, Library et Calendar (D-238) : pages par `follow_pages` (copies dans l'espace
  calendrier du shared sync, `PageDoc::stamp` pour voir un changement, parent tourné) ; My
  calendar par `shared_sync::calendar_share` dans `publish_mirrors` (essais : appeler
  `publish_mirrors`, le minuteur ne tourne pas). Place par l'API : `SharePlace::Place` (base =
  dossier `Cleis-share`), `shares_in`, `url_of`, `at_a_place` ; NAS : `PlaceDialog::shared`,
  essai `shared_sync_on_a_nas` (le faux WebDAV répond 409 sans MKCOL, liste en Depth 1).
  Versions d'un contact : `Contact::set_aside`, `use_contact_version` ; démo `--menu
  contact-version`.
- Audit (09/12/2026, `docs/AUDIT-2026-12-09.md`) : `cargo test -p cleis-app --test e2e
  audit_crawl -- --ignored` clique chaque élément de chaque état de démo (`AUDIT_STATES`,
  `AUDIT_OUT`, `AUDIT_FROM` / `AUDIT_TO`, `AUDIT_SIZE`) et note DEAD / LOST / NOUNDO ;
  `audit_probes` : Précédent / Suivant et Ctrl+Z ciblés. 3 s par clic : par tranches d'états.
- Suites de l'audit (D-239) : barre des éléments cochés = `ui::pick_pill` (posée en
  `absolute` sur la liste, la barre d'outils reste) ; case à cocher = `ui::tick_box` (16 px),
  jamais une case faite à la main. Ctrl+Z du Vault et des Contacts : chaque pas porte son
  onglet (`RecordStep::tab`), Ctrl+Z prend le dernier de l'onglet montré ; plusieurs
  enregistrements d'une même action : `merge_steps_since(len)` ; un dossier : `remember_folder`.
  Library : une action sur plusieurs pages passe par `app.lib_batch(|a| …)` (un Ctrl+Z) ; une
  copie naît à la corbeille (`set_trashed`) puis en sort par `lib_edit` (sinon Ctrl+Z ne
  l'enlève pas). Calendrier : `UndoStep::outside` pour un abonnement.
- Étiquettes des Contacts (71c) : `screens/contact_labels.rs`, couleur dans
  `Preferences::contact_label_colors` ; onglet Linked (71d) montré seulement quand
  `inspector::links_of` n'est pas vide (ou le choix ouvert). Démo `--menu contact-label-menu`.
- Import .ics (71e) : `screens/ics_import.rs` (`ics_text` pour les essais, `demo::ICS_SAMPLE`) ;
  démo `--tab calendar --menu ics-import` ; essai `ics_file_imported_into_a_calendar`.
- Recherche partout (71f) : `screens/search_all.rs` (`hits` sans fenêtre pour les essais) ;
  touche `everywhere` d'`APP_KEYS` ; réglages `search_all`, `search_icon` (ids
  `pref-search-all`, `pref-search-icon` ; l'icône de la barre est `search-all`). Démo `--menu
  search-all` ; essai `search_everywhere_opens_in_place`.
- Bloc Tasks (D-240) : `screens/lib_tasks.rs` ; `task_pages(s, page)` donne les pages dont il
  liste les tâches ; `page_blocks::projects` rend (page, nom, tableau, numéro) et
  `number_of(node)`. Titre dépliable : `Block::heading()` (H1-H3 ou Toggle à `view` `h1`…),
  jamais `kind == H1` seul pour un titre. Barre de sélection : `ui::pick_pill` posée sur la
  fenêtre par `deferred` (`ui::WINDOW`). Un tableau dont toutes les colonnes affichées ont leur
  largeur ne s'étire plus (`stretch`). Essais : survoler l'en-tête (`lib-head-…`) avant de
  glisser son bord (`lib-edge-…`).
- Fond (D-241) : teinte par `Tokens::with_background` (avant `with_accent`) ; image lue par
  `main.rs` dans `Session::background` quand `prefs.background_image` change. Un panneau
  latéral nouveau prend `.map(|d| ui::side_bg(d, "<clé>", s, t))` au lieu de `.bg(t.surface)`
  (avant tout enfant) ; un fond qui recouvrirait une partie déjà peinte se pose seulement
  quand le jeton est opaque (`t.chrome.a >= 1.`, barre de titre) ; démo `--menu
  background|background-image|background-everywhere`, essai
  `background_hue_and_picture`. Réglages en groupe (`calendar.*`…) : un champ nouveau d'un
  groupe se fusionne seul (`settings::GROUPS`) ; calendrier de compte : `OutsideCal::share`.
- Étiquettes (D-242) : couleur d'étiquette d'une organisation par
  `share_label` (`SharedLabels`, sorte `clabel`), relue par `contact_fields::load_shared`, espace par
  `contact_labels::shared_space`. Import : jamais de
  champ créé d'office (`Target::NoteLine`). Champ supprimé : `ask_delete_contact_field`
  (`cfield-delete-<id>`, survol `cfield-<id>`) ; essai `contact_field_deleted_and_label_colour_shared`.
- Import Notion, fichiers (D-243) : `Imported::attachments` (page, bloc, chemin dans l'archive) ;
  l'appli range chaque fichier (`store_file`, `PageDoc::new_file`) puis `set_target` du bloc.
  Essai `notion_pictures_and_files_imported` (titre unique : la démo a déjà « Workflows »).
  Tables : `import_linked` (membres, contacts : `contact_in`, `Links`) ; aucun contact créé.
- Compte professionnel, boîte partagée (D-244, D-283) : `SendingUi::work` (connexion
  `work_sign_in`, `save_signin`) ; `Mailbox::base()` (`/me` ou `/users/<boîte>`), `scopes_of` ;
  plus de calendriers de boîte (D-283) : `is_mailbox_calendar` ne sert qu'à effacer les anciens
  (`drop_mailbox_events`). Un seul Cleis synchronise (`mailbox_due` : `last_by`, relève après
  trois tours). Essai `work_account_and_shared_mailbox` (tests/org.rs, `fake_graph` : jamais de
  `run_until_parked` entre `signin-work` et la réponse du navigateur). Démo `--menu
  signin-work|signin-work-signed` (Server), `mailbox-shared` (`--page org-contacts`).
- Comptes de calendrier écrits par défaut (D-283) : `accounts::write_fully` (adoption d'un
  compte), `write_by_default` une fois (`CalendarPrefs::write_on`) ; Write tasks d'un compte les
  retire des autres (`set_target`). Sauvegarde auto qui échoue : `Session::backup_failed`
  (une heure), jamais un message à chaque tour du minuteur.
- Settings (D-284) : plus un onglet, la roue `settings_gear` (main.rs, id `tab-Settings`) et
  `toggle_settings` (retour par `before_settings`) ; pages sans sous-sections : `lists_subs`.
- Billing (D-245) : un enregistrement passe par `crate::billing::save` / `save_all` + `also`
  (Ctrl+Z de l'onglet, `Billing::undo`), jamais `put_bill` seul ; un changement appelle ensuite
  `billing_saved` (publie `bshared`, `again` : jamais `org_sync` direct, deux synchros à la fois
  renvoient les mêmes lignes). Une case est demandée au dessin (`field_box`, `bare_box`, clé
  `set.*`, `q.<id>.*`, `i.<id>.l.<n>.*`…) et faite par `ensure_billing` ; sa valeur écrite par
  `bill_commit` (Entrée, sortie). Projets : la Library doit être lue (`load_library`, fait par
  `bill_go` et l'ouverture de l'onglet). Accès : `billing::space(s)` (membre), `offered`,
  `is_admin`, `sees_margin`, `sees_costs`, `sees_time_of`. Démo `--bill …` ; essais :
  `billing_quote_to_payment_and_purchase`, `billing_space_for_its_members`.
- Espace créé (D-245) : `OrgSession::making` jusqu'à un état du serveur qui le liste ; ses lignes
  attendent (`org_run` ne pousse que vers des espaces connus de l'état).
- Interrupteurs d'un tableau (D-246) : un tableau de projets se lit par `n.meta.projects`, ses
  dates au calendrier par `n.meta.calendar` (`dated_tables`), jamais par ses champs
  (`is_projects` ne sert qu'à l'import). Un modèle qui en a besoin les allume dans
  `templates::build`. Essai `table_switches_projects_and_calendar` ; la section est en bas du
  panneau Columns (`table_switches`).
- Fondus du calendrier (D-248) : la grille ne s'anime entière qu'au changement de `view_period` ;
  un filtre passe par `calendar_prefs_with` (instantané `AgendaUi::fade`), la semaine et le mois
  dessinent `drawn(s)` (cartes qui s'effacent comprises), les essais lisent `shown_titles` (sans
  elles) ; une carte absente d'une fenêtre d'essai après un filtre : attendre 250 ms réels puis
  redessiner (`calendar_hours_double_click_sweep_and_filter`). `Flip::leave` / `cold`.
- Réglages réunis (D-249) : un id de page ancien reste valable (`settings::canonical`) ; pour
  savoir la page montrée, `settings::on_page(s, "Server")`, jamais `s.settings_page == …`. Un
  titre de page passe par `ui::page_heading`. Essais : les pages sont plus longues,
  `reveal(cx, h, id)` fait défiler `settings-body` jusqu'à l'élément ; fenêtre de `tests/org.rs`
  haute de 2000 px.
- Settings › Accounts (D-249, 74a) : `screens/accounts.rs` ; `cards(s)` réunit par adresse les
  comptes de calendrier (`prefs.calendar.outside`) et ceux qui gardent le coffre (`sync.remote`,
  `copies`, `account_of`) ; ids par rang de carte (`set-acc-seg-<n>`, `set-acc-tasks-<n>`) : un
  essai prend le rang par `accounts::cards`. Mode d'un compte : `mode` / `set_mode` (Off = `used`
  faux). Un calendrier d'une autre personne : `OutsideCal::owner()` (jamais partagé, `cal_share`
  rend Nobody), liste relue à chaque lecture (`outlook::relist`).
- Droits demandés (D-250) : toute connexion Microsoft / Google demande tout d'un coup
  (`Cloud::all_scopes`) ; chaque renouvellement garde les siens (`Cloud::scopes`,
  `outlook::SCOPES`, `mailbox::scopes_of`) pour qu'un compte connecté avant renouvelle encore.
  Un compte de calendrier garde le coffre sans nouvelle connexion : `vault_to_account`
  (`acc-sync-use-<n>`).
- Cartes côte à côte (D-249, remarque du 11/12 16:54) : `ui::two` leur donne la même hauteur ;
  jamais deux cartes de contenu très inégal sur une ligne (Backups reste seule).
- Glissements partagés (13/12/2026) : un `Flip` sert plusieurs zones ; `sweep()` (au rendu)
  n'oublie que les clés qu'aucune zone n'a lues à l'image d'avant ; essais : `Flip::came()`.
- Rectangle de sélection (13/12/2026) : `marquee::starts_over("lib")` le laisse partir d'un
  bloc (`capture_any_mouse_down`), `scrolled` garde le coin au défilement ; essais : envoyer
  un `ScrollEvent` (`w.scroll` annule le rectangle).
- Copier / couper des blocs : `LibraryUi::clip` garde les blocs, `paste_clip` les remet avec
  de nouveaux ids ; après un collage ou une page créée, `main_focus` reprend le clavier (sinon
  Ctrl+Z ne part pas).
- Taille du texte (75b/c) : marque `<sz:s|l|xl>` sur tout le bloc (GPUI n'a pas de taille par
  morceau de ligne) ; échelle de la page `Meta::text_size` ; `page_blocks::text_scale`.
- Icônes des sous-sections des réglages : `ui::sub_icon(titre)` (une entrée par titre nouveau).
- Image d'un fichier (75d) : `lib_glance::glance` (lu une fois, en fond), `face` pour la
  dessiner ; aperçu redimensionné par `PreviewResize` (le départ pris au clic,
  `resize_from`), hauteur `h:<px>` dans la vue (`view_height`).
- Health (77a-c) : `HealthUi::places` (Where, `WherePick`), `open` (lignes dépliées, clé : le
  premier élément) ; fuites : `crate::leaks` (`check_leaks`, `follow_leaks`, `count`), jamais le
  réseau en démo ni en essai sans `pwned_stand_in` ; la démo remplit `demo::leaks`.
- Reelin (D-251) : `is_record_kind` partout où une sorte est vérifiée ; un format partagé qui
  change casse `cleis-core/tests/formats.rs` (régénérer par `write_format_fixtures`, le noter
  dans `docs/FORMATS.md`).
- Import des mots de passe (D-253) : ordre JSON → HTML → XML → CSV (`screens/import.rs`) ;
  `import_xml::xml_preview` / `import_html::html_preview` rendent un `Preview` de colonnes
  Bitwarden (`folder`, `name`, `login_uri`…) ; un en-tête inconnu passe par
  `import_csv::guess_target`. Essai `import_xml_and_html_exports` (l'onglet Vault s'ouvre après
  chaque import : recliquer `tab-Settings`).
- HTML vivant dans une page (D-254) : `ensure_inline_web` (appelé par `main.rs` après
  `ensure_viewer_web`) lit `Files::inline_places` (bornes posées au dessin de la fenêtre
  d'aperçu) et tient `inline_webs`, coupée par le défilement et par ce qui flotte (D-311).
  Jamais `Page::new` au dessin (`inline_making`).
- Mise à jour du serveur (D-255) : le suivi lit `/v1/hello` et `/v1/server-update` par
  `conn.client.get`, jamais par `Conn::retry` (qui se reconnecte et demande un code). Paquet
  nommé dans le journal : `selfupdate::named_in_zip`.
- Calendriers Microsoft (D-256) : `outlook::ms_calendars` (`/me/calendars` + `/me/calendarGroups`,
  pages suivies, ids dédoublonnés) ; faux Graph : groupes `g-mine`, `g-people`.
- Calendrier ajouté par un membre (D-258) : `canShare` faux hors calendrier par défaut → `owner`
  vide (`Some("")`) : jamais publié comme le sien ; le faux Graph de `tests/cloud.rs` rend
  `canShare` faux pour le groupe « People's calendars ».
- Métiers des contacts (D-260) : `Contact::trades` ; dans l'appli, une clé `trade:<nom>` passe
  par le code des étiquettes (`contact_labels::{trade_key, has, tags_mut, name_of}`) : filtre
  `ContactFilter::Label("trade:…")`, couleurs dans `contact_label_colors`, menu du clic droit.
  Boîte de la fiche : `contacts::tag_box(…, trade)` (`add-trade`, `trade-input`), sidebar
  `cf-label-trade:<nom>`. Colonne `trades` montrée par défaut (D-269) ; une colonne de base nouvelle
  rejoint un coffre existant par `column::with_new_contact_builtins` ; essais : `contact_click`
  (clic près du bord gauche d'une ligne).
- Fiche d'un contact (D-260) : E-mail et Phone ont toujours une boîte (`Field::Email(0)` sur une
  liste vide, ajoutée par `set_row` à la saisie) ; les lignes vides sont retirées à l'ouverture
  (`drop_empty_rows`, sauf la ligne qu'on vient d'ajouter : `focus_next`) ; Birthday montré
  par `contacts::birthday_shown` (`added_birthday`). Tab : `contact_tab` (capture de
  `IndentInline` / `OutdentInline` sur l'inspecteur). Métiers et étiquettes sous Notes : un
  essai qui clique `add-label` fait défiler `contact-body` d'abord.
- Health, ignorer (D-259) : `Preferences::health_ignored` (`HealthIgnored::covers(kind,
  password_changed)`), `ignore_health` / `unignore_health` ; section `health-ignored`
  dépliée si `folded_sections` contient `health-ignored-open`. Démo `--menu health-ignored`,
  `health-ignore-menu` ; essai `health_problem_ignored_and_back`.
- « +N » d'un jour (D-262) : `AgendaUi::rooms` (cartes qui tiennent, mesurées à l'image) et
  `day_list` (liste ouverte) ; ids `more-<jour>`, `day-list`, `day-list-close`. Démo `--menu
  cal-plus|cal-plus-open`, essai `calendar_full_day_plus_n` (deux images avant de chercher).
- Nom ou titre tapé sur place (D-264, option B) : `ui::in_place(id, t, input)` (trait
  pointillé, boîte d'accent au survol par `group_hover`, l'anneau du champ en saisie) ; l'`Input`
  garde son apparence, bord et fond rendus transparents.
- Liste des projets du formulaire (D-265) : `projects_ranked(s, q, choisi)` (jamais `projects`
  seul, qui trie par nom) ; pas de ligne None ; démo `--menu task-project-on`.
- Champ à remplir (D-264) : `ui::needed(t, vide, champ)` + `ui::needed_icon(id, t, info)` en
  `suffix` de l'`Input` (ids `edit-name-needed`, `contact-name-needed`, `form-title-needed`,
  `lib-title-needed`) ; un nom ou un titre en boîte prend `TEXT_LG` sur l'`Input` lui-même (la
  taille du parent ne passe plus quand l'apparence est gardée).
- Notification cliquée (D-263) : `open_note(kind)` (`agenda_org.rs`) ; les boutons de la ligne
  arrêtent la propagation.
- Sous-sections des réglages (D-270) : `page_heading("Titre anglais")` ; une tête après la
  première est une sous-section de groupe (`subs::head_slot`), ses cartes ne sont pas listées.
  Essais : `sub-<tête>` (`sub-Navigation`, `sub-Shortcuts`, `sub-Devices`). Icône :
  `ui::sub_icon` (titres traduits relus par `i18n::english_of`).
- Réglages verrouillés (D-271) : `settings::page_locked(s, page)` ; essai
  `sensitive_settings_lock_with_the_tabs`.
- Dossier d'un élément (D-272) : `screens/folder_pick.rs` (`line`, `toggle_folder_pick`,
  `folder_pick_to`, `folder_pick_make`) ; ids `edit-folder`, `folder-search`,
  `folder-to-<espace>`, `folder-make-<n>` ; démo `--menu folder-pick|folder-make` ; essai
  `item_folder_chosen_and_made_from_the_inspector`.
- Listes des étiquettes et métiers (D-273) : dans `contacts::tag_box` ; ids `make-label` /
  `make-trade`, `pick-label-<nom>`, `more-label-<nom>` (survol de la ligne avant le clic) ;
  Entrée par `KeyNav::is_for` sinon le nom tapé ; démo `--menu contact-trade-menu`.
- Carte du calendrier sur place (D-277) : `open_line(Line, …)` ouvre le formulaire sans le
  dessiner (`WorkForm::inline`) ; `form_dialog(…, true)` rend le contrôle de la ligne
  (`line_row`) ; `commit_line` enregistre par `save_form_in` ; `follow_line` (au dessin)
  enregistre Repeat / Project au choix et la ligne d'une carte quittée ; boîtes du titre, des
  notes et du lieu dans `AgendaUi::detail_boxes` (`ensure_detail_boxes`, `commit_detail_text`).
  Ids `line-<when|people|project|repeat|calendar>`, `line-done`, `detail-title`,
  `detail-notes-box`, `detail-place` ; démo `--cal detail-task-<when|people|project|repeat>`.
  Lieu : `outside::place_of` / `set_place` (jamais `e.place` seul). Condensée par défaut :
  `AgendaUi::card_editing` (crayon `detail-edit`, ✓ `detail-edit-done`) ; essais : cliquer
  `detail-edit` avant les lignes.
- Lignes cochées (D-278) : `tick_sweep` (glisser), `ticked_rows_key` (Ctrl+C / Ctrl+V /
  Ctrl+D, appelé par `library_key`), Échap dans `close_top` ; essais : la case est prise au
  `mouse_down` (`w.drag_to(case, ligne)`).
- Champ Contact (D-280) : entreprise = `Cell::Text` reconnu par `lib_table::company_named`
  (`companies` pour la liste) ; ids `lib-company-<ligne>-<champ>`, `lib-company-card`,
  `lib-company-contact-<id>`, `lib-cell-contacts`, `lib-pick-company-<nom plié>` ; démo `--lib
  contact-field|contact-company`.
- Projets par numéro (D-281) : `page_blocks::same_project(s, ligne)` (elle d'abord) ; toute liste
  de tâches d'une ligne passe par lui ; ids `lib-same-<ligne>`, `lib-same-to-<autre>` ; démo
  `--lib same-number`.
- Métiers et étiquettes d'une fiche (D-276) : `contacts::tag_box` ; ids `<label|trade>-<nom>`
  (puce, glissable), `un<label|trade>-<nom>` (croix, survol de la puce avant), `<mot>-more`,
  `<mot>-title` (dépli et cible du glisser) ; démo `--menu contact-trades` (trop de métiers).
  Marque de couleur : `ui::colour_mark` (jamais un rond pour une couleur).
- Téléphone, Contacts et balayages (78c, 78n) : une ligne qui se balaie passe par
  `swipe::row(s, RowId, front, largeur, …)` (le `front` porte son id, `m-item-…` /
  `m-contact-…`) ; un appui = `swipe_end` sans mouvement (ouvre l'élément ou le contact) ;
  actions par `swipe::catalog(onglet)` et `Preferences::swipe`. Le voile d'une feuille porte
  `.occlude()` (sinon l'appui ouvre la ligne dessous). Essais : `cx.opened_url()` pour un
  appel ou une carte ; un `div` cherché par `has` porte `.test_support()`.
- Calendrier du téléphone (78c, 78j) : `calendar.rs` (`CalUi` dans `Session::cal`, un
  calendrier = `MINE` ou la clé d'un `OutsideCal`), formulaire `work_form.rs`
  (`Session::form`, ses choix par `Sheet::Pick`) ; une puce posée dans une ligne cliquable
  arrête la propagation (sinon la ligne rouvre sa propre feuille). Une feuille qui couvre le
  milieu de la fenêtre d'essai cache le voile : la fermer par son bouton Done.
- Synchro du téléphone (D-285) : `places.rs` (`Session::kept_at`, `sync_place`, `<coffre>.place.json`) ;
  essais : `app.hosts = CloudHosts::stand_in(adresse)` et `fake_drive` de `tests/e2e.rs` ;
  la réponse du navigateur (`browser_answers`) part avant `run_until_parked`. Un nom de place
  dans `Session` : `place` est déjà l'espace montré.
- Organisations du téléphone (D-286) : `org.rs` (`Session::orgs`, `org_sync(i)`, `org_due`) ;
  `/v1/state` se lit par GET (un POST répond 405) ; essai `tests/org.rs` de `cleis-mobile`
  (cleis-app et seamline-server en dépendances d'essai, serveur dans le processus).
- App téléphone (D-282) : les icônes et Geist viennent de `cleis-app` par `#[path]` /
  `include_bytes!` (pas de copie) ; `theme::apply` après `gpui_kit::init` (sinon les boîtes de
  saisie gardent le fond clair de gpui-component). `src/ios.rs` ne se compile qu'avec Xcode.
  Android ici : `cargo clippy -p cleis-android --target aarch64-linux-android` (sans NDK) ;
  `cleis-mobile` pour Android demande le NDK (SQLite en C) : seulement sur le PC. Émulateur :
  APK `-Release` (le débogage plante dans le pilote Vulkan de l'émulateur, `debug_utils` de
  wgpu), tâche planifiée « Cleis emulator », `ci\android\try.ps1 -Apk <apk>` ; Gboard ouvre
  parfois ses tutoriels par-dessus l'appli (les fermer avant de conclure à un défaut).
- Texte anglais affiché autrement que sa clé (16/12/2026, D-290) : `i18n/en.json` (Library →
  Stack) ; jamais renommer la clé (ids, enregistrements, `fr.json` la gardent).
- Tab dans le calendrier : gpui-component prend Tab (Root) ; la touche passe par l'action
  `SwitchCalendarView` liée au contexte `CleisCalendar` (`screens/main.rs::bind_keys`, posé par
  `CleisApp::new`).
- Événement venu d'un compte puis gardé dans Cleis : `Event::kept`, jamais réécrit vers un
  compte ; `outlook::drop_written_twice` reprend ceux écrits deux fois avant (D-289).
- Appareil oublié (D-290) : `Device::forgotten`, `erase_if_forgotten` ; un essai qui le vérifie
  met `a.demo = false` et `s.forgotten_checked = 0`.
- Glissement d'un volet qui revient : `Moves::start(clé, [0., 0.])` au clic qui le rouvre, sinon il
  repart de la largeur qu'il avait en partant.
- Split view (D-291) : `shown` garde le volet dessiné (`AgendaUi::pane`, posé puis remis à
  `None` par `split_view`) ; le survol d'un jour se range par volet (`pane_part`). Hauteur d'une
  heure : `agenda::hour_h()` (échelle posée au dessin par `set_scale`), jamais une constante.
- Default du calendrier (D-291) : `outlook::default_calendar` (`None` : le premier calendrier
  Cleis) ; `accounts::make_default` y met aussi les tâches. Un calendrier Cleis après le premier :
  clé `cleis:<id>` dans le formulaire, `Event::cal` dans l'événement.
- Contacts d'un compte (D-291) : `account_contacts` (enregistrement `mbox` personnel
  `acct:…`) ; `mailbox::of_shown` ne les voit pas (espaces cachés de l'organisation seulement).
  Essai `account_contacts_read_and_written` (le faux Graph sert les contacts quand `ofolders`
  n'est pas vide).
- Transfert (D-291) : le dialogue ne s'ouvre jamais en démo ni dans les essais
  (`transfer_settle_empty` met `later`) ; un essai l'ouvre par `transfer.settled = true`,
  `later = false` (`--menu transfer`).
- Téléphone ajouté (D-292, 85a) : `cleis_places::pair` (`Host` côté ordinateur : `beacon`,
  `poll` ; `find`, `join`, `Joining::receive` côté téléphone) ; ordinateur
  `screens/add_phone.rs` (`Session::add_phone`, fil d'écoute, `approve_phone`), téléphone
  `cleis-mobile/src/pairing.rs` (`Welcome::pair`, `Phase::Added`, PIN `<coffre>.pin`).
  Essais : `app.pair_beacon_to` (ordinateur) / `app.pair_port` (téléphone) vers 127.0.0.1, les
  minuteurs d'interface avancés par `advance_clock` ; démo `--menu add-phone|add-phone-asking`,
  téléphone `--pair typing|asking|added`.
- Caméra du téléphone (D-294) : `cleis_android::android::camera` (NDK, seul `unsafe`) ;
  `cleis-mobile/src/scan.rs` (`follow_scan` au dessin, `scan_tick`, `Welcome::scan`) ; QR lu
  par `cleis_places::pair::read_qr`. Essais : `app.camera_stand_in` (une image prise une fois)
  puis `cx.notify()` (sinon rien ne redessine) ; démo `--pair camera`. Vérifier le crate :
  `cargo clippy -p cleis-android --target aarch64-linux-android`.
- Java du téléphone (D-295) : `packaging/android/java` (javac + d8 dans `android-build.ps1`,
  rien ne le compile ici) ; Rust → Java `cleis_android::android::bridge::call` (méthode
  publique de `CleisActivity`, textes), Java → Rust `Native.call` → `cleis_native_call`
  (`cleis-mobile/src/native_calls.rs`, testé par `answer`) ; dans l'appli tout passe par
  `MobileApp::java` (essais : `FakeJava` de `tests/e2e.rs`). Empreinte `bio.rs`
  (`<coffre>.bio`), listes du widget / appels / rappels `kept.rs` (`keep_lists` à
  l'ouverture et après une synchro), carnet `phone_book.rs`, images `library::add_files`.
  Une feuille ouverte couvre la page dans les essais : la fermer avant de cliquer un bloc.
- Dossier Stack (D-296) : `stack_dir.rs` (`path`, `plan`, `round`, `stack_tick`, index
  `.cleis/index.json`) ; jamais le dossier de l'utilisateur dans la démo ni les essais
  (`StackState::stand_in`, `stack_folder()` rend `None` sans lui) ; un tour ne part que sur une
  Library lue en entier (`load_library`). Essai `stack_folder_holds_the_readable_tree`.
  Octets des fichiers (étape 2) : `Vault::use_blob_dir` (`<Stack>/.encrypted`), lus par
  `pieces::blob_bytes` (jamais la colonne `sealed` seule : vide quand le morceau est dehors) ;
  toute copie qui quitte l'ordinateur en un fichier (sauvegarde, serveur) remet les octets.
  Parties des barres latérales : `ui::space_part(t, active)` + `ui::space_line(t)`.
- Stack de l'organisation (D-297, 88a) : protection d'un élément sans choix propre par
  `lib_files::space_protection` (jamais `prefs.library.protection_default()` seul) ; choix de
  l'organisation dans `SharedLabels::ENCRYPT_NEW` (espace de sa Library) ; les étiquettes d'un
  `SharedLabels` se lisent par `labels()`. Essai `organization_stack_protection` ; démo `--page
  org-stack`.
- Usages de la boîte (D-297, 88c/88d) : `mailbox_ask` → `ask_dialog` → `mailbox_ask_continue`
  (cases faites par `ensure_mailbox_inputs`) ; un dossier lié vit dans `Mailbox::at(&link.from)`
  ; envoi par `mailbox::send_mail`. Faux Graph de `tests/cloud.rs` : `/users/<boîte>/…` servi
  comme `/me/…` (`Cloud::users`), `sendMail` gardé dans `Cloud::sent`. Démo `--menu
  mailbox-ask|mailbox-ask-shared|invite-send`.
- Barre latérale du calendrier (D-293) : `agenda_org::calendars_section` (Cleis + comptes),
  `people_section`, `outside::subs_section`, dans l'ordre `agenda_org::side_order` ; un glisser
  passe par `dnd::DraggedSide` et `side_drop`. Messages de synchro : `Session::toast_tone(texte,
  ok)` (gardé tant que `toast` est ce texte) ; démo `--menu toast-synced|toast-failed`, `--cal
  split-month`. Volets de Split view : poignées `MONTH_KEYS` / `HOURS_KEYS` par rang.
- Déplacement en cours (maquette 90) : `org_move::MoveRecord` gardé par `move_switch` (réglage
  `org_move:<clé>`, `Session::org_moves`, `load_records`) ; `under_way(s, clé)` montre la carte
  (`moved_card`) et éteint Move… jusqu'à `until`. Démo `--menu move-card|move-card-all`.
- Organisation sur serveur en mémoire (D-299, S-13) : base `vol` attachée, vues TEMP
  `spaces` / `records` / `purged` / `merges` (colonne `ord` au lieu de `rowid`) ; toute écriture
  nomme son schéma (`Vault::sch(espace)`, `main.` / `vol.`) ; VACUUM par `vacuum_into` (vues
  retirées). Départ du disque : `screens/leave_disk.rs` (`before_sync` ; plus de départ depuis 0.5.8). Octets
  d'un fichier : `pieces_missing` puis `fetch_pieces`. Page du serveur : `org_storage::page`
  (`on_server`).
- Verrouillage (D-299) : `AccessRule::again()` (secondes), jamais `again_hours` seul ;
  `Local::pin_secs`, `org::again_of`. Essais : `pol-lock-<0|1|2>`, `pol-access-with-<n>`,
  `pol-pin-again-<n>`.
- Split view (D-299) : une clé d'animation ou une mesure d'un jour passe par `in_pane` /
  `room_of` (sinon les volets se partagent les places). Copies des tâches : `no_task_twice`
  avant tout envoi Microsoft.
- Données d'un serveur déplacées sur sa machine (D-300, maquette 93) : `open_relocate` ouvre le
  dialogue 61b avec `Browse::server` (`ServerSide`) ; `browse()` rend celui de l'organisation
  montrée s'il est ouvert ; listes par `/v1/storage/folders`, déplacement par
  `org_relocate` (`/v1/storage/relocate`, puis `/v1/storage` toutes les 2 s). Essais :
  `seamline_server::relocate::hold_restart()` (pas de redémarrage du serveur de l'essai).
- NAS (D-300) : `webdav::split_url` rend `(hôte, chemin, plain)` ; sans schéma = https ;
  `http://` seulement sur le réseau local ; le premier Connect passe par `place_probe`
  (`PlaceDialog::found`, `chosen` ; ids `dav-found-https`, `dav-trust`, `dav-use-http`).
  Copies SMB : `Provider::Smb` (copies de l'organisation seulement), `place_smb` →
  `org_storage_spec`.
- Seamline par `rev` tant que son étiquette attend ; `[patch.crates-io] sspi` vers le même
  commit (S-14) : à changer avec les quatre dépendances.
- Déplacement en cours (D-300) : `org_move::under_way(s, clé)` rend un `MoveRecord` (coffre,
  `State.moved_in`, ou déduit de `here_since`) ; `until` 0 = pas de dernier jour.
  Members › Show : `OrgUi::member_show` (`MemberShow::keeps`). Ligne Stack :
  `org_storage::stack_row` / `stack_card` (page Stack de l'organisation), lus de `Storage.stack`.
- People par groupe (D-302) : `agenda_org::group_people` (sans moi), `group_ticked`,
  `listed_groups`, `ungrouped` ; jamais `g.members` seul pour un affichage. Split view :
  `split_panes` (groupes en dernier). Ids `group-fold-<g>`, `group-tick-<g>` (tiret : une
  partie), `gperson-<g>-<m>`, `gperson-tick-<g>-<m>`. Essais : la démo range Hugo et Ines dans
  des groupes (vider `p.groups` pour viser `person-<id>`).
- Heures (D-302) : `band_h` = `panel_width(s, "cal-band", 118)`, poignée `cal-band-grip`
  (`PanelDrag`, lâcher par `end_panel_resize`) ; `hour_h()` vaut 40 sauf Fit the hours in use
  (`fit_hours`, plage `AgendaUi::in_use_last`, mesurée à l'image d'avant) ; en Split view tous
  les volets suivent `HOURS_KEYS[1]` et seuls ceux de rang 1 ont la gouttière (`gutter_w`).
- Stack d'une organisation sur son serveur (D-303) : `stack_org.rs` (`Remote` dans
  `StackState::remote`, `stack_org_tick` appelé après `stack_tick`) ; l'arbre par
  `stack_dir::plan_where` (espaces de l'organisation), jamais `plan_full` (sans les organisations
  volatiles). Essais : `stand_in` posé (sinon rien ne part avec `no_shortcuts`), `r.read = None`
  pour relire l'index tout de suite ; essai `organization_stack_kept_by_its_server`.
- Journaux (D-304) : `s.client_log.add(niveau, source, message, détail, organisation)` ;
  les messages de la barre y entrent seuls (`log_toast`, appelé par `toast_for` et
  `watch_toast`) ; un même message dans les 3 s n'est pas compté deux fois (ligne écrite avant
  avec ses détails). Page `screens/logs.rs`, dessinée hors du défilement des réglages ; démo
  `--page logs`, `--menu logs-picked|logs-server|logs-toast` ; essai
  `logs_kept_picked_copied_and_ignored`. Liste longue d'un onglet : table en `flex_1().min_h_0()`
  autour de l'`uniform_list` (sinon hauteur nulle, rien ne s'affiche).
- Espaces à tous (D-305) : `screens::org::everyones` (non réservés, connus par leur sorte), donnés
  par `give_everyones` à chaque membre, admins compris ; l'invitation envoie `everyones` (plus
  de `InviteForm::spaces` affiché). Sorte d'un espace : `space_kind` (Vault, Contacts, Stack,
  Calendar, Other) ; Stack = `SpaceInfo::library`, dans `Session::stack_spaces` (jamais dans
  `s.spaces`). Ids : `space-kind-<sorte>`, `spaces-new-<sorte>`, `spaces-others`,
  `others-row-<id>`, `join-<id>`, `sm-add-<id>` (menu `sm-add-<id>-<membre>`),
  `sm-remove-<id>-<membre>` (survol de `smrow-…`), People `spaces-<membre>` (survol de
  `member-<membre>`). Démo `--menu spaces-others|space-add|people-reserved` ; essai
  `every_space_not_reserved_reaches_admins` (tests/org.rs).
- Boîtes et doubles (D-306) : tout plan de synchro de contacts passe par `cleis_core::mailbox::plan`
  (identité, plafonds, `erases_too_many`) ; un dossier distant, un seul dossier lié. Une fiche
  fusionnée par l'appli (`clabel`, page) ne se réécrit que si la fusion change le contenu
  (`to_write`, `changed`) : une copie mise à part diffère par son chiffrement seul. Envois
  répétés : `org::hold_runaways` (essai `a_record_sent_in_a_loop_is_slowed_down`).
- Partagé par l'organisation (D-310) : ce que tous les membres partagent va dans l'espace commun
  (`contact_labels::common_space`, celui du calendrier, jamais supprimé), dans sa fiche
  `SharedLabels` (clé `\u{1}…`) ou dans celle de l'espace concerné ; jamais dans un dossier que
  l'on peut supprimer. Espace unique : `org::only_space(s, clé, "calendar"|"unfiled"|"admins")`,
  `org::admin_space` (jamais `o.hidden` : il tient aussi les espaces de Reelin). Essai
  `what_the_organization_shares_is_kept_for_all`.
- Place du conteneur : quand il manque de la place, `cargo clean -p` sur nos crates (les vieilles
  variantes de cleis-core et seamline-server pesaient 9 Go), jamais `out` à la main.
- Ce qui flotte (D-311) : tout élément posé par-dessus la fenêtre porte `ui::cover()` (déjà dans
  `menu_box`, `scrim`, `pick_bar`, la barre de texte, les messages ; info-bulle :
  `ui::tooltip`, jamais `Tooltip::new(...).build` seul), sinon une page HTML le recouvre. Vues
  web placées après le dessin (`code_view::follow_webs`). Sur un vrai PC :
  `cargo run -p cleis-webview --example check`.
- Callout, citation (D-311) : blocs tenus dans `Block::children` ; tout parcours des blocs d'une
  page prend `flatten` / `every_block`, jamais `n.blocks` seul. Dépôt : `Side`, `landing`.
  Démo `--lib callouts|callouts-drop` ; essais `callouts_quotes_and_code_take_blocks`,
  `files_dragged_in_and_out_of_a_media_folder`.
- Audit (D-312) : une place distante se lit dans son cache et s'écrit par `sync::outgoing`, jamais
  dans le cache lui-même. Avant de lire des fichiers du Stack personnel (synchro, sauvegarde,
  verrouillage) : `stack_ready()`. Morceau à la place : `Listed::changed` décide, jamais le nom seul.
- Rechiffrement (D-312) : `org_prepare_rekey` / `rekey_job` (parties de 16 Mio), espaces en attente
  `ToMake` (`org_make_spaces`), lignes non envoyées par l'index `records_unsent`. Ce qui manque
  n'est pris pour supprimé que si l'espace est entièrement là (`OrgSession::partial`, `full`).
- Comptes (D-312) : modifier un événement passe par `graph_change` / `google_change` (GET puis
  PATCH des seuls champs changés) ; l'empreinte envoyée est `as_sent`, jamais celle d'après.
- Ctrl+Z (D-312) : une tâche changée depuis la Library porte `UndoStep::library` et une place
  `CALENDAR_STEP` dans `undo_order` ; `RecordStep::made_in(tab)` pour un contact changé depuis le
  Vault.
- Quitter, verrouiller (D-313) : jamais `cx.quit()` ni `lock` directement depuis un bouton :
  `app.leave(Leave::Quit | Lock(…) | …)` (`screens/leaving.rs`) envoie d'abord ce qui attend. Démo
  `--menu leave|leave-lock|leave-sending` ; essai `quitting_sends_what_waits_or_asks`.
- Séries d'un compte (D-313) : ce qui est envoyé passe par `as_series(e, series_on(s))`, son
  empreinte par `sent_print` (`~rep:` : règle, jours, heures) ; essais `repeated_events_are_series_in_…`
  (faux comptes qui déplient les séries, `by_days`).
- Illisible (D-313) : une nouvelle synchro qui déduit un effacement d'une absence vérifie
  `vault.has_unread(sorte, espace)`.
- Restauration (D-313) : `sync::brought_back` ; une sorte nouvelle qui appartient à un compte ou à
  l'ordinateur s'ajoute à `STAY` dans `Vault::restore_from`.
- Coffre et dossier synchronisé (D-314) : jamais un coffre ouvert là où un autre programme écrit ;
  `folders::synced_by`, `in_use_elsewhere`, `keep_here` (au démarrage, rien retiré avant que
  `location.json` soit écrit). Démo `--welcome-have DOSSIER`, `--welcome-place DOSSIER` ; une démo
  dont le coffre est dans un tel dossier : `TMPDIR=/tmp/x/Dropbox`. Tout ce qui déplace un coffre
  appelle `stack_stays`.
