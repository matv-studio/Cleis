# Cleis — état

## 30/12/2026 — 0.5.9 construite sur GitHub (Seamline 0.5.10, D-314, maquette 100)
Brouillon, l'utilisateur publie. Ordre conseillé quand un coffre est dans un dossier synchronisé :
l'ordinateur qui l'ouvre d'abord (mise à jour, « Keep a copy here »), attendre la synchronisation
du dossier, puis les autres (« I already have a vault »). Ajoutés après le 26/12 : garde de Add a
place, clé du trousseau faite une seule fois (Mac), zbus et zvariant (avis RUSTSEC, Linux).
CI Windows (PC) rouge tant que `cargo` n'y est pas retrouvé (réglages ci-dessous).
« I already have a vault », coffre dans un dossier synchronisé, « Keep a copy here ». Essais :
`one_synchronized_folder_for_every_computer`, `vault_in_use_waits_until_kept_there`,
`folders::tests`. PC du bureau injoignable : versions à construire sur GitHub (`tag.yml`,
`inputs[build]=true`) ou au bureau quand il répond (réglages `_Outils` → `_Interne\_Tools\_Dev`
à corriger d'abord : variables, WSL, tâche de l'émulateur, service de la CI, scripts
`tools/local/`). À vérifier en vrai : un Mac dont le coffre est dans Synology Drive, le nom de la
marque laissée par Synology Drive (`.SynologyWorkingDirectory`, non confirmé ; le nom du dossier et
la case servent sinon).
Essais Mac chez GitHub (premier passage complet, 26/12) : `cleis-app --lib` vert ; deux essais de
fenêtre d'avant la 0.5.9 à regarder sur un Mac : `another_vault_without_a_password` ne finit jamais
(sans doute le trousseau, non vérifié), `a_nas_by_webdav` échoue. Exclus du job `test-macos`, comme
dans `check.ps1`.

## 25/12/2026 — à faire, pas urgent
- Import des mots de passe : doublons mal reconnus dès qu'il y a des dossiers (« En suspens » 27).
- Mac : certificat de signature stable, pour ne plus refaire l'autorisation Accessibilité à chaque
  version (« En suspens » 25) ; noms et étapes de macOS 27 dans la carte du remplissage (26).

## 22/12/2026, soir — 0.5.8 construite (Seamline 0.5.10, D-307 à D-313)
Brouillons des deux versions sur GitHub, l'utilisateur publie. Essais Linux, Windows et Mac verts.
Ordre d'installation : serveur en 0.5.10, puis tous les ordinateurs en 0.5.8 (les événements
répétés ne partent en séries qu'à partir de là, `outlook::series_on`).
Contenu : boîte reconnectée (D-309), fenêtre « Moving local data » retirée, plus de Stack dans
Spaces (D-308), tout ce qui est à l'organisation tenu par le serveur (D-310), retours sur le Stack
et les Contacts (D-311), audit (D-312, `docs/AUDIT-2026-12-22.md`) et ses suites (D-313).
À vérifier en vrai :
- événements répétés sur un compte Microsoft et un compte Google (ici, seulement de faux comptes) ;
- pages HTML par-dessus lesquelles passe un menu (Windows, Mac) ; fermeture sur Mac (⌘Q) avec un
  changement non envoyé ;
- la boîte de l'organisation à reconnecter une fois ; doubles à nettoyer par Merge & fix.

## 21/12/2026, soir — 0.5.6 puis 0.5.7 (Seamline 0.5.9)
- 0.5.6 : Settings › Logs (D-304), espaces non réservés à tous et espaces par sorte (D-305,
  maquette 98). Brouillon construit, remplacé par 0.5.7 (à ne pas publier).
- 0.5.7 : plus de contacts faits deux fois avec une boîte Microsoft / Google (D-306 :
  identité, un dossier distant par dossier, plafonds, refus d'un effacement massif) ;
  événements et copies de tâches faits une fois dans Google et Outlook (`event_tx`,
  `ics::google_id`, 409 changé) ; fiche des couleurs d'étiquettes réécrite seulement si elle
  change, coupe-circuit `org::hold_runaways` ; calendriers de compte fusionnés réglage par
  réglage (D-307, case Tasks) ; Logs au pied de la barre d'Activity ; code mort retiré.
- Mise à jour du serveur depuis Cleis : reproduite sur le PC (service d'essai, 0.5.7 → 0.5.9
  et 0.5.4 → 0.5.9 sans GitHub, archive apportée) : réussie en 8 s ; pas de défaut trouvé.
  À tester en vrai sur le serveur de l'organisation (0.5.6 → 0.5.9), panneau ouvert.
- À faire : `seamline-server init` lancé par SSH sur Windows (USERDOMAIN = WORKGROUP) ne
  restreint pas les droits du dossier de données (`restrict`, icacls) ; doubles déjà faits à
  nettoyer par Merge & fix ; second « Uncategorized » à supprimer.

## 21/12/2026 — 0.5.5 (Seamline 0.5.6)
- Carte « Moving local data to server » à la place des éléments de l'organisation seulement
  (`org::leave_shown`, `leave_disk::card`), plus par-dessus toute la fenêtre ; historique des
  sauvegardes de l'organisation : 5 dernières puis « Show N more » ; refus du serveur nommé
  par sorte (`refused_kind`), sans parler du rôle.

## 18/12/2026, 23 h — 0.5.4 refaite (Seamline 0.5.6 réétiquetée, D-303)
- Étiquettes et brouillons Cleis 0.5.4 et Seamline 0.5.6 supprimés par l'utilisateur, refaits
  sur les nouveaux commits. Option B (D-303, S-15) : le serveur tient le Stack d'une
  organisation volatile ; `clear_left` ne part plus.
- Calendrier : cartes de plusieurs jours sur le haut des jours, cartes d'un jour collées
  dessous, une hauteur, plus de défilement par jour, « +N » toujours là ; poignée posée sur le
  bas de la bande (jamais de balayage) ; Split view : une colonne d'heures, molette sans
  défilement de côté ; repli des groupes plus large ; ligne Fit du menu tenue dans le menu.
- Débordements : `audit_overflow` (e2e, ignoré par défaut) mesure chaque élément de chaque état
  de démo contre son parent ; à lancer par tranches avant une version.

## 18/12/2026 nuit — 0.5.4 (Seamline 0.5.6, D-301, D-302)
- Maquettes 94 et 95 codées (People par groupe, groupes en dernier en Split view, moi une
  fois en Team ; poignée de la bande des tâches, heures communes aux volets, Fit the hours in
  use, plus d'échelle de temps). Barre de la roue du fond = clarté (maquette 96 à curseurs
  refusée), contraste du sombre éclairci ajusté seul. Menu « … » sur sa propre ligne de Members ;
  menu Contact rouvert sur un nom tapé ; fond de la partie personnelle retiré sans organisation.
- Seamline 0.5.5 étiquetée sur le mauvais commit, jamais construite : 0.5.6 la remplace.
- PC : WSL refusait son disque (`ERROR_SHARING_VIOLATION`) pendant que FreeFileSync (relancé
  par RealTimeSync à chaque changement de `C:\MATV_LOCAL`) copiait `_Outils\wsl\...\ext4.vhdx`.
  Exclus des six configurations (`_Documents\FreeFileSync_config`, copies d'avant dans
  `_backup_2026-12-18`, script `_Interne\_Tools\_ci\ffs-exclude.ps1`) : `\_Outils\wsl\` et
  `\_Interne\*\ci\depot\target\`. La machine virtuelle `cowork-vm` (vmmem) est celle de l'app
  Claude : ne pas l'arrêter. iMac : disque plein (cible de débogage de Cleis, 96 Go) vidée.
- En suspens : membre fantôme « S » vu par un collègue en 0.5.3 dans Members.

## 18/12/2026 soir — 0.5.4 en préparation (D-300, maquette 93)
- Settings › Server › Sync & backups : Move… des données sur la même machine (dialogue 61b
  servi par le serveur, `Browse::server`), états Moving… / Moved ; + Network folder (SMB) ;
  NAS sans https forcé (`webdav::probe` : https et certificat, ou http sur le réseau local) ;
  Every day / week. Members › Show (Not signed in since…, Blocked). Carte Move in progress
  tirée du serveur (`State.moved_in`, `here_since` pour un déplacement d'avant 0.5.5).
- Essayé : SMB contre un vrai Samba (`organization_copied_to_a_network_folder`, `#[ignore]`,
  `CLEIS_SMB_TEST`), http contre un petit serveur (`webdav::tests`), déplacement des données
  contre le vrai serveur (`organization_kept_on_its_server_only`).
- Canevas : le nôtre rendait mal (feuille de styles et images restées chez Y9eQ) : assets
  copiés, références réécrites, anciens fichiers retirés.

## 18/12/2026 — état des lieux, retours sur la 0.5.3 (D-300)

- 0.5.3 publiée (Seamline 0.5.4). Organisation Alunites déplacée du NAS vers le serveur
  Windows ; Stack personnel déplacé sans souci.
- Retours : carte des membres pas encore déplacés absente, « Move… » des données qui ouvre le
  déplacement du serveur, copies NAS refusées sans https, dossier Stack de l'organisation
  resté sur le PC, pas de dossier Stack côté serveur. Diagnostic et choix : D-300.

## 17/12/2026 soir — 0.5.3 (D-299)

- Organisation sur serveur gardée en mémoire seulement (S-13), départ du disque au premier
  démarrage, page Sync & backups du serveur (maquette 91), verrouillage refait (maquette 92),
  Blocked / Unblock, Split view par ce qui est coché, molette sur Day / Week / Month, copies des
  tâches jamais écrites deux fois. Serveur : Seamline 0.5.4.
- Suite : app téléphone sans rien sur le disque ; onglet Mail (maquettes 89).

## 17/12/2026 après-midi — après la 0.5.2 (D-298)

- 0.5.2 construite (brouillon), Seamline 0.5.2 publiée complète (Build de GitHub).
- Retours de 15:14 à 15:34 corrigés (D-298), Seamline 0.5.3 préparée (S-10). Demande de 15:34 :
  la version Windows seule construite pour essai avant tout commit.
- 16:13 : déplacement vers un serveur Windows en « Step 1 failed » : l'exe de
  Seamline 0.5.2 demande `VCRUNTIME140.dll` (Seamline S-11 : 0.5.3 en `crt-static`) ; le script
  note le code de sortie. Contournement : vc_redist.x64 sur la machine. Demande de 16:13 : plus
  de build avant la fin des tâches en cours.
- 16:23-16:35 : tâches « Disponible » dans Teams, Entrée qui referme l'édition d'une carte,
  retour visuel des synchros manuelles (comptes, liens, contacts, boîte), bande du mois en
  large quand la place le permet (option 3 gardée par jour) ; captures FR relues en entier.
- Reste : porter dans Reelin l'archive apportée (S-10) et le journal des installations ; textes
  FR qui débordent (captures FR relues) ; téléphone.

## 17/12/2026 matin — lot 87 (D-296)

- Fait et poussé : boîte des usages avant la connexion d'un compte, interrupteur Tasks et ⟳
  par compte, formulaire d'événement, « + New », General en premier, tâche repliée au second
  clic, molette sur les vues d'un tableau, cartes du calendrier d'un tableau, recherche de
  version du serveur (préversions), parties des barres latérales (87a), Stack dans son dossier
  (87b, première étape : arbre lisible écrit et tenu à jour, Settings › Stack).
- Puis : relecture du dossier (.md, .csv, fichiers changés ou posés), octets des fichiers hors
  du coffre (`<Stack>/.encrypted`, D-296 étapes 1 et 2). Maquette 88 (Stack de l'organisation,
  usages de la boîte du serveur, invitations envoyées) faite ; tout validé à 11:13.
- Demande de 11:13 : messagerie intégrée mise de côté (grosse maquette plus tard) ; le
  téléphone d'abord ; avancer seul, puis construire la version (0.5.2) quand tout est fini.
- Lot 88 codé (D-297) : Stack de l'organisation (88a), My account › Stack (88b), usages de la
  boîte et plusieurs boîtes partagées (88c), invitations envoyées (88d). Demande de 11:16 : la
  version de bureau construite avant tout travail sur le téléphone.
- Demandes de 12:07 à 12:13 : disques d'un serveur Windows dont le shell SSH est PowerShell
  (scripts en `-EncodedCommand`, `nas::ps_encoded`) ; Move… dans la carte du serveur ; version
  plus récente de Seamline cherchée à l'ouverture de la page du serveur (aussi dans Reelin,
  `d8a8b86`) ; Cleis sur Seamline `v0.5.2` (la 0.5.1 publiée était le brouillon sans `macos-arm64` : 0.5.2 refaite complète).
- Suite : 0.5.2 (notes, `check.ps1`, étiquette, `release.ps1`) ; puis téléphone (D-296
  étape 4, émulateur) ; D-296 étape 3 (serveur et places, version de Seamline d'abord).

## 17/12/2026 nuit — téléphone, lot natif (D-295)
Demande de 01:55 : le Java, finir le téléphone, un premier build local seulement (APK sur le
PC, ni étiquette ni brouillon). Fait : Java dans l'APK (`CleisActivity`, javac + d8),
empreinte et keystore, remplissage du système, widget 2FA, rappels en notifications, noms
sur les appels, clé 2FA par la caméra, images dans une page, import du carnet du téléphone,
empreinte avant d'approuver un ordinateur. Essais : `fingerprint_opens_the_vault`,
`totp_key_read_by_the_camera`, `pictures_added_to_a_page`, `native_calls`, `phone_book`, `kept`.
APK local : `ci\android\1a6c1c2\cleis-mobile-release.apk` (33,9 Mo, x86_64 et arm64). Sur
l'émulateur : `CleisActivity` démarre (question de la caméra), aucun plantage, autofill,
filtrage d'appels, widget et rappels enregistrés par le système.
Reste : un vrai téléphone (l'émulateur du PC n'affiche plus l'appli, même l'APK d'avant),
iOS, lignes Autofill / Reminders / Names on calls de Security à valider (hors maquette 78k).

## 16/12/2026 soir — 0.5.1 (D-292, D-293)
0.5.0 publiée. 0.5.1 : téléphone ajouté depuis l'ordinateur (85a), lot 86 (barre latérale du
calendrier dans l'ordre choisi, Accounts dans Calendars, synchro en couleur, Stack, flèche,
croix), corrections de 17:01 (Split view, barre de défilement, Time scale 60, Into / Its
folders, crayon). Construction lancée sur accord de 17:42 (« construit la 0.5.1 »).
Pendant la construction : caméra du téléphone pour le QR (D-294 : Camera2 du NDK, `rqrr`,
essai `computer_qr_read_by_the_camera`), non poussée pendant `release.ps1`.
Émulateur : permission et flux de la caméra vérifiés ; l'émulateur n'affiche plus l'appli (noir,
même avec l'APK du matin), à regarder. Ensuite : essai de la caméra sur un vrai téléphone, Face ID / empreinte, secret
du PIN dans le Keystore, essai réel PC ↔ téléphone sur le Wi-Fi.

## 16/12/2026 — 0.5.0 (D-289 à D-292)
Demandes de 11:03 à 15:22 et lot 84 (maquettes validées) codés : + New dans les onglets, clic
droit sur les onglets, Sync devices | Sync server, flèche au survol, période en menu et Split
view, Time scale, Settings › Accounts (Default, contacts des comptes), transfert de My calendar
et de Team planning, calendriers Cleis, Settings › Calendar refait, recherche du calendrier
retirée, partage d'un calendrier de compte au clic droit, groupe replié qui ferme l'élément,
trait des noms (D-292). Construction de la 0.5.0 lancée (accord de 13:03 et 15:38).
Étiquette v0.5.0 sur `9d71965`, `release.ps1` fini (Windows, deux Mac, `SHA256SUMS`, version
GitHub). Après la version : le téléphone ajouté depuis l'ordinateur (85a, D-292) codé, avec
essais (`phone_added_from_settings`, `phone_added_from_a_computer`, `cleis_places::pair`).
Reste : caméra du téléphone, Face ID / empreinte, secret du PIN dans le Keystore ; essai réel
PC ↔ téléphone Android sur le Wi-Fi (pare-feu Windows à l'écoute TCP, balises UDP).

## 15/12/2026 soir — 0.4.9 (D-283, D-284)
0.4.8 publiée. 0.4.9 : demandes de 17:01 et de 17:46 (D-283 : boîte partagée sans calendriers,
un seul admin la synchronise, mot de passe de session Windows, serveur Windows par SSH en
morceaux SFTP de 32 Kio, verrouillage suivi aussitôt, sauvegarde qui échoue, comptes écrits par
défaut, Quick Access sur l'écran de la fenêtre au Mac) et Settings en roue dentée (D-284,
maquette 83a-A). `check.ps1` vert sur `74ae977` (un essai de fondu instable sous Windows,
`unticked_calendar_fades_its_cards_only`, repassé 3/3), étiquette v0.4.9, brouillon « Cleis v0.4.9 » fait (Windows, deux Mac, `SHA256SUMS`) : l'utilisateur publie.
Reste : coffre abîmé d'un Mac de l'équipe (dans un dossier synchronisé,
commandes données), contacts d'organisation chez les autres membres à revérifier.

## 15/12/2026 — 0.4.8 (D-269)
0.4.7 et Seamline 0.5.0 publiées ; SeamlineServer installé sur le NAS, CleisServer retiré à la
main (son `.uninstall.sh` avait une fonction vide : corrigé dans Seamline, `88de59f`).
- Fait : colonne Trades montrée par défaut, ajoutée aussi aux coffres existants (D-269).
- Fait : D-270 à D-276 (réglages groupés et verrouillés, dossier depuis l'inspecteur, listes
  d'étiquettes, retards de deux jours ouvrés, survol des cartes, copie des blocs, Ctrl+Z d'une
  ligne, métiers et étiquettes d'un contact, marques de couleur), D-277 (carte du calendrier
  modifiée sur place, 81c-A), D-278 (lignes cochées : glisser, Échap, Ctrl+C / Ctrl+V / Ctrl+D,
  barre qui monte), D-279 (formes des maquettes 81, première passe).
- Fait aussi : D-280 (82b, contact / entreprise / nom tapé), D-281 (82c, projets par numéro),
  Ctrl+Z : tâche créée depuis un bloc Tasks (remembered avant), lien appris retiré.
- 0.4.8 : `check.ps1` vert (Windows, Mac), étiquette v0.4.8 sur `b73396a`, `release.ps1` fini
  (Windows + deux Mac, `SHA256SUMS`, brouillon « Cleis v0.4.8 ») : l'utilisateur publie.
- Outils du téléphone (demande de 12:57) : `tools/local/setup-android.ps1` (PC : JDK 17, Android
  CLI de Google, plateforme 36, build tools 36.0.0, NDK r28c, cibles Rust, cargo-ndk ;
  `-WhatIf`) et `tools/local/setup-ios.sh` (iMac : vérifie Xcode, sa licence, le SDK iOS et
  l'identité de signature ; ajoute les cibles Rust ; `--check`). Lancés le 15/12 : PC prêt
  (platform-tools, android-36, build tools 36.0.0, NDK 28.2.13676358, cargo-ndk) ; iMac : cibles
  Rust seulement, Xcode absent (App Store, licence, identifiant Apple : l'utilisateur).
- App téléphone commencée en GPUI (D-282, `crates/cleis-mobile`, `docs/CONCEPTION-telephone.md`
  § 6) : déverrouillage, Vault, élément, feuilles Place / Filters, Lock, balayages (78g).
  Plateforme Android portée (`crates/cleis-android`), APK construit sur le PC
  (`android-build.ps1`) et essayé sur l'émulateur du PC (déverrouillage, Vault, élément,
  copie) ; pas encore sur un vrai téléphone. Suite : autres onglets, Réglages › Swipe
  actions, iOS (Xcode), maquette 78 en parcours d'utilisateur.
- App téléphone en pause (demande de 16:55).
- Demandes de 17:01 (D-283) : calendriers de boîte partagée retirés ; un seul admin synchronise
  la boîte (refus « Rétabli ») ; contacts de la boîte de nouveau écrits ; mot de passe de la
  session Windows sans nom d'utilisateur ; serveur Windows par SSH reconnu par `%OS%` et
  installé par `setup.cmd` ; sauvegarde qui échoue relancée une heure après, un seul message ;
  comptes de calendrier écrits par défaut, tâches comprises. Reste : coffre abîmé d'un Mac de l'équipe
  (commandes données), Quick Access sur l'écran de la page (Mac), Settings en roue dentée
  (fait, D-284), contacts d'organisation chez les autres membres à revérifier sur la vraie
  boîte.
- Essai instable relevé le 15/12 : `subpages_and_folders_shown_in_their_page` (« Ctrl+Z: its
  link goes ») a échoué une fois sur la CI Linux (`1b782c0`), passé à la relance ; la frappe
  groupée à 900 ms (D-155) dépend sans doute du temps réel.
- PC → iMac : le câble direct (`imac`) ne répond plus le 15/12 ; `check.ps1 -Mac
  imac-wifi` passe par le Wi-Fi. Hors 0.4.8 si
  l'utilisateur ne le demande pas : suite de la passe de style écran par écran (D-279), 82b dans
  Billing et le formulaire de tâche. Ensuite (demande de 12:57) : scripts
  d'installation des outils Android (PC) et iOS (iMac).

## 14/12/2026 — 0.4.7 étiquetée (D-252 à D-268)
0.4.6 publiée ; serveur du NAS déjà en 0.4.6 (`/v1/hello`). Aucun build lancé (demande du 13/12 :
pas de build avant d'être demandé).
- Fait (demande de 12:00) : import des mots de passe en XML et HTML (D-253) ; HTML vivant dans
  une page (D-254) ; suivi de la mise à jour du serveur sans reconnexion (D-255) ; types de
  contact retirés, champs choisis par personne qui voyagent avec le contact (D-252) ;
  calendriers des collègues lus par `calendarGroups` (D-256).
- Fait (demande de 12:42) : liste des projets du formulaire = nom puis numéro aligné à droite
  (le nom passe derrière) ; taille du texte du menu de page sur la ligne « Text size », boutons
  plus petits ; Health : titre « One password » retiré (« N items »).
- À vérifier sur Windows / Mac : vue web d'une page, liste des projets, ligne Text size.
- 14:24 : maquettes 79a, 79b, 79d validées avec remarques et codées (D-259, D-260) ;
  calendriers ajoutés par un membre plus publiés comme les siens (D-258). Canevas rangé : page
  « Validées » (lots 75, 76, 77, 79a/b/d), « 78 Téléphone · à valider », « 79c · à valider »
  (interrupteur « Sync my Private Data », sans réponse).
- 15:20-15:51 : icônes Ignore alignées ; 79c codé (D-261) ; lot 80 validé (option A) et codé :
  « +N » d'un jour plein (D-262), boîtes visibles et triangle orange des champs à remplir
  (D-264, option B choisie à 16:37 : trait pointillé, boîte d'accent au survol) ; clic sur une
  notification qui ouvre son sujet (D-263) ; liste des projets sans None, décocher, plus
  probables d'abord (D-265) ; numéro d'un nouveau projet laissé vide (D-266) ; copie depuis Quick Access sans ramener Cleis (D-267) ;
  ouverture avec la session réparée (D-268).
- Serveur commun (D-257) : Seamline v0.5.0 en brouillon (build GitHub ; le serveur macOS
  Apple silicon, dont la machine GitHub n'est pas venue, construit sur l'iMac et ajouté à
  l'archive par le PC). Cleis 0.4.7 sur l'étiquette v0.5.0, étiquetée sur `f6f6896`, construite
  par `release.ps1` (essais Windows et Mac passés ; câble de l'iMac tombé, Mac par le Wi-Fi) :
  brouillons Cleis v0.4.7 et Seamline v0.5.0 prêts. L'utilisateur publie Seamline puis Cleis,
  puis installe `SeamlineServer_0.5.0_x86_64.qpkg` sur le NAS à la main.

## 13/12/2026 nuit — contenu de la 0.4.6 (D-251)
**0.4.6 en brouillon** (étiquette sur `f617059`, CI verte, `check.ps1` Windows et Mac OK,
`release.ps1` fini à 05:38 : Windows, deux Mac, serveur) ; l'utilisateur publie. Maquettes
téléphone (lot 78, à valider) sur le canevas ; captures du README refaites (`fc5029d`).
- Liste de 01:04 (15 points) : étiquettes des Contacts par section ; numéro de dossier ou de
  projet lu dans sa table (`number_field`) ; « Subscriptions for everyone » sous la connexion
  de Mailbox ; scintillement des sections et des onglets de vues (`Flip` balayé par image) ;
  replier un groupe ferme l'élément ouvert ; rectangle de sélection commencé sur un bloc et qui
  garde son coin au défilement ; boîte d'un long texte à la bonne largeur (`WRAP_MARGIN`) ;
  adresse tapée seule → signet ; Ctrl+Z de toute la page et après couper-coller ; couper-coller
  d'une image ; Colour seulement pour légende et code ; Turn into avec les titres repliables.
- Maquettes 75a (icônes des sous-sections), 75b/75c (taille du texte : bloc entier, limite de
  GPUI : pas de taille par mot), 75d (image de chaque fichier, aperçu redimensionnable à
  gauche, à droite, en bas : `lib_glance.rs`, `PreviewResize`), 76a (menu de page en groupes
  ou réduit, bouton en haut à droite, `menu_compact`), nouvelle page faite dans une page
  ajoutée en lien.
- Bloc code : Entrée reste dans le bloc, Retour arrière au début ne le change plus en texte.
- Health refait (maquettes 77a-c) : tuiles qui choisissent la liste (contour de l'accent),
  Where et Sort nommés, puces des filtres, un mot de passe partagé = une ligne dépliable, No 2FA
  un chiffre seulement ; fuites vérifiées par Have I Been Pwned (k-anonymat, au démarrage et à
  Scan, après accord ; politique `no_leak_check`).
- Reelin (D-251) : sortes `r.…`, espaces `SpaceInfo::app` cachés, formats gelés
  (`docs/FORMATS.md`, essai `formats.rs`), compteur `/v1/counter` ; Billing retiré de
  l'interface (code des écrans encore compilé, à effacer). Le serveur du NAS doit être mis à
  jour pour le compteur et les sortes `r.`.
- Reste : cause de l'onglet de démarrage (filet de sécurité en place depuis la 0.4.5).
- Téléphone (lot 78, 21:09 à 21:31) : 78e-n ; place et filtres en boutons fins sous les
  onglets, feuilles du bas ; balayages validés, réglables (78n). Suivi : `docs/CONCEPTION-telephone.md`.

## 11/12/2026 midi — contenu de la 0.4.5 (demande de l'utilisateur, 12:42)
La 0.4.5 réunit tout ce qui suit. **Prête à construire** sur `4bd1444` (version 0.4.5, CI
verte, `check.ps1` Windows et Mac OK, 11/12 ~17:50 ; ajouté 17:12 : onglet de démarrage
redemandé à la première image, sans cause trouvée sur Linux (essai mot de passe et « Nothing »,
ordre des onglets changé : bon) ; Dates in the Calendar seulement pour un tableau daté) ; attend la validation de l'utilisateur pour
`tag.yml` (sha complet) puis `release.ps1`. Ajouté à 15:07 à la demande de l'utilisateur : tous
les droits d'un coup (D-250), Copy into Cleis calendar, Add a place depuis Accounts (74l),
d'autres cartes deux par deux. Compactage fait aussi (16:04, dans la 0.4.5) : Autofill, Calendar,
Billing ; People, Security (politique, chiffrement), Mailbox, Library, Import & export gardent
leurs cartes pleine largeur (tableaux ou listes).

**Déjà sur `main` (CI verte)**
- Lot 70 Billing (D-245) : projets, devis, factures, achats, marges, Factur-X PDF/A-3,
  envoi par Graph (`Mail.Send`, `Mail.Send.Shared` à ajouter dans Entra).
- Interrupteurs des tableaux (D-246) : « Rows are projects », « Dates in the Calendar »,
  éteints par défaut.
- Langue des documents de facturation (D-247, français par défaut), cadre BT-23, codes 386
  (acompte) et 503 (avoir d'acompte).
- Calendrier (D-248) : seules les cartes ajoutées ou retirées par un filtre s'animent.
- Réglages raccourcis (D-249, 74i) : Security (+ Devices), General (+ Navigation, Keyboard
  shortcuts) ; organisation : Organization (profil, serveur, sauvegardes), People (membres,
  espaces), Security (politique, chiffrement), Calendar, Mailbox, Billing, Import & export.
- Calendriers d'autres personnes (D-249, remarque de 12:19) : un calendrier partagé avec un
  compte (Graph `owner`, rôle Google autre que *owner*) n'est plus publié aux membres comme
  celui du titulaire ; la liste des calendriers d'un compte est relue à chaque lecture (un
  calendrier ajouté dans Outlook apparaît).

**Lot 74 en cours (maquettes 74a–74l validées à 11:56)**
- Poussé (`c442117`, `9119cee`) : page Settings › Accounts (`screens/accounts.rs`) : une carte par
  compte (calendrier et/ou stockage du coffre), Sync & backups (rôle Main / Copy), Calendar Off /
  Read / Read and write en un clic, « New events go to », Write tasks, calendriers du compte,
  Contacts' calendars (interrupteurs ; ceux d'un membre visible dans Team ne sont pas répétés).
  Settings › Calendar garde un lien vers Accounts.
- Reste :
  - 74b : fait (`accounts::use_for_dialog`, `AgendaUi::use_for`, démo `--menu use-for`) ; un
    compte connecté est lu et écrit d'office (74c), ses calendriers de contacts cochés. Reste :
    une connexion avec tous les droits (calendriers, contacts, fichiers, envoi), réutilisée pour
    le même compte ;
  - 74h : fait (`ConfirmAction::DisconnectAccount`, compte dans `AgendaUi::disconnect`) ;
  - Copy into Cleis calendar : fait (`OutsideCal::keep`, gardés à la déconnexion, allumé pour
    un compte nouveau) ;
  - 74e/74f : calendriers des contacts rangés sous leur compte dans la barre latérale (après
    ses calendriers, sans ceux des membres que Team montre) ; couleur par clic droit
    (`CtxTarget::CalOutside`, `AgendaUi::ctx_cal`, `outside::colour_menu`) : fait ; partage de lecture (`Calendars.Read.Shared`, getSchedule pour les
    disponibilités) ;
  - 74j : fait (Calendar au pied du formulaire d'un événement ; « Also in … » pour une tâche
    quand Write tasks est allumé, `outside::form_task_calendar`). 74c fait : écriture en un clic depuis
    le volet du Calendar (`outside::write_toggle`, id `cal-acc-write-<adresse>`) ;
  - 74k : fait (Main sur chaque principal, cinq icônes Keeps qui ouvrent le menu de la place,
    Backups et New device côte à côte). 74l fait : Add a place propose d'abord les comptes déjà
    connectés (`add-acc-<n>`, `vault_to_account`) ;
  - mise en page compacte (`ui::two`) : Security (Two-factor et Clipboard côte à côte),
    Organization (Identity et Account key), Sync & backups (Backups et New device) ; à étendre
    page par page ;
  - essais, captures, notes anglaises de la 0.4.5, CLAUDE.md, DECISIONS.

## 10/12/2026 soir (lot 70 Billing codé, D-245)
- Onglet Billing complet (70a-70j, 70f sans étiquettes d'activité) : modèle `cleis_core::billing`,
  données `crate::billing`, écrans `screens/billing.rs`, `bill_projects.rs`, `bill_docs.rs`,
  `bill_rates.rs`, PDF `bill_pdf.rs` (Factur-X PDF/A-3 par `page_pdf::Sheet`). Démo : `--tab
  billing --bill overview|projects|project|quote|quote-add|send|invoices|invoice-rejected|payment|
  purchases|rates|clients|freelancers|settings|contact|cal-detail|cal-time` (captures `bill-*`).
- Essais : `billing_quote_to_payment_and_purchase` (e2e), `billing_space_for_its_members` (org,
  vrai serveur), `an_invoice_carries_its_factur_x`, tests du cœur.
- Serveur à mettre à jour (sortes `b…`). Version suivante 0.4.5 (notes prêtes).
- D-246 : interrupteurs « Rows are projects » et « Dates in the Calendar » des tableaux (éteints
  par défaut, allumés par les modèles Projects / Social media planning).
- Nom : Library gardé. En attente : validation du lot 70 en vrai ; langue des documents et
  cadre de facturation BT-23 (proposés, non faits).

## 10/12/2026 fin d'après-midi (0.4.3 en brouillon, D-241 à D-243)
- 0.4.3 étiquetée sur `89c6556` (CI verte, essais Windows et Mac OK) ; `release.ps1` 16:16 →
  16:37, brouillon fait. Serveur du NAS à mettre à jour (sorte `clabel`).
- Après la 0.4.3 (notes `docs/notes/v0.4.4.md`) : import Notion des images et fichiers joints
  (D-243), colonnes liées aux contacts, membres, étiquettes, sous-listes. Exports « Workflows »
  (onglets → sous-pages) et « Outils » (tables rangées dans leurs dossiers, colonne Contact
  ajoutée aux Prestataires) réadaptés ; d'autres pages Notion vont suivre.
- 0.4.3 : brouillon prêt (16:37), à publier par l'utilisateur.
- Fait (D-244) : 73d-73f codées (compte professionnel, boîte partagée, Team, Settings ›
  Calendar). Version 0.4.4 lancée.
- En attente de validation : lot 70
  (facturation), nom de la Library.

## 10/12/2026 après-midi (0.4.3 en cours, D-240)
- Fait et poussé : tâches des projets (72a, 72b), liste des projets, sous-tâches, bloc code
  copiable, titres dépliables, dossiers médias, tableaux (largeurs et ordre des colonnes),
  barre de sélection, glisser des blocs, Planning / Team, contacts à tous, adhésion qui suit un
  serveur déplacé, correctif de mise à jour lente du serveur. Notes dans `docs/notes/v0.4.3.md`.
- Fait (D-241) : 73a partage par calendrier de compte ; réglages fusionnés un par un dans les
  groupes (calendrier…), comptes repris sur un autre ordinateur ; 73b / 73c couleur et image de
  fond (Settings › General › Appearance).
- À faire : maquette 73d (compte de travail par Microsoft / Google, boîte partagée : calendriers
  cochés vers Team Planning, Read only / Read and write, privés en Busy hachuré ; contacts du
  serveur avec étiquettes gardées), à valider avant code. Places de synchronisation : propres à
  chaque ordinateur, proposition possible.
- Fait (D-241, D-242) : fond par parties (73g-73j), types hors de la barre latérale, couleurs
  d'étiquettes partagées, champs supprimables, import sans champ créé, catégories Outlook,
  tâches des projets dans la vue Calendar d'un tableau. Serveur à mettre à jour (sorte `clabel`).
- À valider : maquettes 70 (Billing), 73d-73f (compte de travail, boîte partagée). Nom de la
  Library : choix de l'utilisateur attendu.
- 0.4.2 : brouillon à publier par l'utilisateur.

## 10/12/2026 (0.4.2 en préparation, D-239)
- Maquettes 71a à 71f validées (02:32) ; tout l'audit du 09/12 corrigé : lots A (bugs : rôles,
  Précédent / Suivant, Ctrl+F par onglet, heure des sauvegardes, Transfer retiré, Ctrl+Z
  complété), B (mise en page), C (cases et barre de sélection communes, flèches de tri,
  info-bulles), D (couleurs, menus animés), E (étiquettes des Contacts, Linked, Activity qui
  ouvre l'élément, Sort by des Contacts, raccourcis listés, fichiers dans « @ », import .ics,
  recherche Ctrl+K avec ses deux réglages), texte 35 (chaînes françaises) et les cas de Ctrl+Z
  à confirmer (essai `undo_cases_confirmed`). Deux défauts de l'utilisateur corrigés (ligne sous
  l'onglet choisi, poignée des panneaux sous les dossiers).
- 0.4.2 étiquetée sur `80856ce` (Version + correctif RUSTSEC-2026-0662), essais Windows et Mac
  passés ; brouillon créé le 10/12 à 10:04 (6 fichiers) : https://github.com/matv-studio/Cleis/releases
  (brouillon v0.4.2), à publier par l'utilisateur. Builds Windows et Mac en même temps (demande du
  10/12) : 25 min de l'étiquette au brouillon, numéro de version changé (tout recompilé).
- Prochaines étapes : publication par l'utilisateur ; import d'une colonne « Type de contact »
  proposé pour la 0.4.3 (fichier des prestataires fait le 10/12).
  Maquettes 70 (Billing) en attente de validation.

## 09/12/2026 (0.4.1, D-232)
- Audit complet (demande du 09/12 au soir) : rapport `docs/AUDIT-2026-12-09.md` (bugs, mise en
  page, charte, animations, parité, Ctrl+Z, Précédent / Suivant ; lots A à E proposés, rien de
  corrigé). Outils gardés : essais `audit_crawl` et `audit_probes` (`#[ignore]`) de
  `tests/e2e.rs`, états ajoutés à `appshots.sh`. Parcours incomplet : calendrier et formulaires.
- Serveur du NAS mis en 0.4.0 à la main (commande notée dans `CLAUDE.md`).
- Planning édito Notion : fichier `Planning Edito RS.csv` (12 mois fusionnés, 99 publications) ;
  importé en 0.4.1, il donne un Social media planning complet (vues par mois, réseaux en
  étiquettes, membres par nom).
- 0.4.1 : maquettes 68a à 68g (remplissage verrouillé sans Cleis devant, menus des tableaux,
  couleurs d'étiquettes, retour à la ligne, Next 30 days, vues masquées, vues par mois), correctif
  du verrouillage par onglets d'une organisation (Vault).
- 0.4.1 relancée (build arrêté, étiquette refaite) avec trois correctifs : Contacts › clic droit ›
  Import… ouvrait l'import du Vault ; menu des colonnes de l'import CSV sans défilement (Skip
  caché en bas : Skip en tête, la molette fait défiler le menu) ; export Outlook en français
  (deux « Titre », « Adresse de courrier », adresses Exchange). Contacts de l'équipe :
  un export CSV de contacts réel (3 135 lignes → 3 120 contacts, 15 doublons fusionnés).
- Après-midi (D-233) : 3 000 contacts fluides (doublons gardés, listes virtuelles), import des
  contacts d'une organisation, mot de passe Windows quand Windows Hello manque, onglets de vues à
  la molette, sous-menu Views, projets sans le planning. Maquettes 69a à 69e validées (D-234) :
  à coder ensuite (mois passés, bouton Page, Shared sync, contacts d'org dans une boîte mail,
  calendrier écrit sur un compte, Team Planning masqué en vue Team).
- 17 h (D-236) : Shared sync codé (69c / 69c2) : carte sous Sync, menu des places, compte
  commun Google Drive / OneDrive par le web, SFTP, dossier ; dossiers du Vault et des Contacts
  cochés, gardés dans le coffre et copiés dans le shared sync, suivis dans les deux sens. Reste :
  Library et Calendar partagés, NAS et GitHub, 69d, puis l'audit complet.
- 18 h (D-237) : 69d codé : contacts d'une organisation tenus dans une boîte mail Outlook ou
  Google (Settings › organisation › Contacts), Read only / Read and write, dossiers liés,
  connexion dans l'espace des admins. Reste : l'audit complet (16:16).
- 19 h (D-238) : écarts de 69c / 69d comblés (Library et Calendar dans le Shared sync, NAS et
  GitHub, choix au Join, version gardée dans l'historique d'un contact, rôles retirés à côté des
  noms). Prochaine étape : l'audit complet (16:16).
- En suspens : l'import du Vault pourrait reconnaître un fichier de contacts et l'envoyer vers
  l'import des Contacts (à maquetter si voulu).

## 08/12/2026, après-midi (0.4.0 refaite, D-230, D-231)
- L'utilisateur a retiré l'étiquette v0.4.0 : la 0.4.0 est refaite avec D-230 (clavier et menus
  des blocs, Advanced table, ouverture en mode Tabs, calendrier) et D-231 (maquettes 67 :
  onglets verrouillés par l'organisation, journal de la mise à jour du serveur).
- v0.4.0 = 4aa2401 : CI verte, `check.ps1` Windows + Mac sans échec, étiquette par tag.yml,
  brouillon fait en local (16:49, six fichiers). Reste : publication par l'utilisateur ; serveur
  du NAS à mettre en 0.4.0 une fois à la main (le journal de mise à jour vient avec lui).
- En suspens : panneau de droite décalé après Team + plein écran (étapes demandées).

## 08/12/2026 (0.4.0, D-202 à D-229)
- 0.3.9 publiée (9b78368) ; 0.4.0 = tout ce qui a suivi (`docs/notes/v0.4.0.md` : liste de
  19 points du 07/12, Library :
  Turn into de la sélection, tableaux à soi, barre des tableaux dans une page, vues supprimées,
  tableaux étirés, Suppr / Retour arrière dans l'arbre ; heures balayées par heure entière ;
  un seul rôle Admin ; réglages fusionnés réglage par réglage).
- v0.4.0 = ce38e51 : CI verte, `check.ps1` Windows + Mac sans échec, étiquette par tag.yml,
  `release.ps1` lancé le 08/12 à 03:4x avec les fenêtres de suivi (PC : « Cleis build 0.4.0 » ;
  Mac : Terminal par `mac-live.sh`). `folders::migrate` reste au démarrage (déplacement des
  dossiers pour qui saute la 0.3.9). Serveur à mettre à jour avec l'appli.
- Reste : publication par l'utilisateur ; bouton de
  mise à jour du serveur dans Cleis (attente de l'info-bulle / du journal) ; fenêtre Terminal du
  Mac à vérifier ; vue HTML sous Windows à revérifier ; D-216 (copie de tâche restante), D-218.

## 04/12/2026 (0.3.8 en cours, D-197 à D-199)
- Fait : lots 59 (D-197) et 60 (D-198 : serveur qui se met à jour, création par SSH avec
  détection du système, macOS et Windows, 2FA par membre, colonnes de Members, menu Mac, ordre
  des onglets, rejoindre sans attente) ; lot 61 (D-199 : dossier des données choisi sur la
  machine, dialogue des disques et dossiers).
- Lot 62 (D-200, maquettes validées le 04/12) : serveur joignable par plusieurs adresses, fait.
- Aussi le 04/12 : nom en haut à gauche selon l'organisation montrée, Start in sur tous les
  onglets, lot 63 (D-201 : verrouiller une partie de Cleis). Version 0.3.8 commitée ; essais
  Windows + Mac OK (iMac revenu à 12 h 45) ; v0.3.8 = 9213b14, étiquette par tag.yml, brouillon
  fait en local en 37 min. Reste : publication par l'utilisateur, serveur du NAS en 0.3.8 puis
  l'adresse de la seconde carte ajoutée dans Server › Addresses, données absentes chez un membre.
- 0.3.9 (07/12) : correctif VPN quand le Mac du collègue sera accessible (Tunnelblick, `dev tun`,
  routes poussées par le serveur VPN ; tests `nc`, `route`, `PUSH_REPLY`). Maquettes 64 et 65
  validées (D-202, D-203). Fait et poussé : poignée du lecteur, flèches hors de la fenêtre, vue
  code et types de texte, rendu HTML / Markdown et édition, PDF texte, affichages des fichiers
  et dossiers médias, calendrier (65 : seul, formulaire, date de fin), aperçu des liens et
  signets Card / Text / Plain link (a8d2a3a), Word (c2a6156), PowerPoint (e0937d5), lecteur
  audio / vidéo (64d, 64e : crate `cleis-media`, décodage logiciel). Reste : décodage par le
  matériel (VideoToolbox, Media Foundation ; essais sur le PC et l'iMac), audit des animations,
  puis correctif VPN.
  07/12 après-midi : audit des animations (D-204), bande du lecteur et défilement des dossiers
  médias (D-205), calendrier seul (D-206), propriétaire des espaces réservés et copie pour la clé
  Super Admin (D-207), effacer les données d'une place (D-208), dossiers sans « matv-studio » avec
  déplacement vérifié (D-209), croix des groupes dans People (D-210). Pas de build Windows avant la
  version 0.3.9 (demande de 11:25 ; build demandé à 12:19). Emplacement du coffre au choix
  (D-211, bfa2afd, CI verte). Étiquette v0.3.9 posée par erreur sur 2a13e21 (bouton Create vault
  hors fenêtre à l'adhésion) : build arrêté avant le brouillon ; l'utilisateur supprime
  l'étiquette, d'autres ajouts viendront avant la 0.3.9 (07/12, 13:50). Reposer l'étiquette sur
  le commit final, puis `r.ps1` (v0.3.9, `-Mac imac-wifi`).
  07/12 fin d'après-midi : calendrier (D-212 doublons, D-213 heures et filtre, D-214 pas de
  calendrier local d'office, D-215 changer de calendrier, D-216 tâches vers Outlook / Google,
  D-217 privé lu et écrit, recherche centrée), contacts d'un compte importés une fois (D-218),
  pages HTML par la vue web du système (D-219, crate `cleis-webview`, à essayer sur Windows et
  Mac), photo d'un membre par un administrateur (D-220). Build 0.3.9 demandé (16:18) : CI puis
  `check.ps1 -Sha e33312f` (Windows + Mac, lancé 16:5x), étiquette, `r.ps1`.
  À faire côté utilisateur : Entra (`Contacts.Read`), Google (portées agenda + contacts,
  People API, vérification).
  Ouvert : un membre, membre unique, « Synced » sur la seconde adresse mais aucun élément : cause à trouver
  (sa version, ce que montre son Vault demandés).
- Ensuite : version 0.3.8, `check.ps1`, étiquette et brouillon (demandés par l'utilisateur).

## 03/12/2026 soir (0.3.8 en cours, D-195, D-196)
- Fait : envoi d'e-mails retiré (D-195) ; lecteur (taille fixe au zoom, molette, glisser, Ctrl +
  molette selon le type), droits de suppression du calendrier, icônes Cleis des modèles, bouton
  de largeur, poignée des fichiers en haut, SMS masqué, Continue retardé de 0,7 s (D-196) ;
  Quick Access : flèches jusqu'au bout de la liste (200), défilement. Version de test Windows
  `test-1975baf` sur le PC (`_ci\cleis\test-1975baf\`).
- Maquettes 59 publiées (page « 59 » du canevas, 19 planches) : en attente de validation.
  Carte Google / Microsoft compacte, formulaire (calendrier, Private), Busy hachuré, + New double,
  e-mails des contacts vérifiés (MX), Shared sync, abonnements d'organisation, renommer un
  calendrier, notifications dans la barre du bas, lecteur redimensionnable / options / édition
  texte et CSV, média gauche / centre / droite, Office (59m : GridCraft & co., à décider).
- Ouvert : navigateur ouvert à l'écran d'accueil (Google / Microsoft / GitHub) non reproduit.

## 03/12/2026 après-midi (0.3.7, D-192 ; maquettes 58 validées, D-193)
- Mises à jour en direct (`/v1/wait`), droits sans attente, Touch ID → mot de passe du Mac,
  cartes du calendrier, Event ↔ Task, sélection multiple déplacée d'un coup, recherche sans
  sélection automatique, Accessibilité suivie (3 s / 5 min), carte SMS retirée. Notes
  `docs/notes/v0.3.7.md`.
- Maquettes 58 (invitation, appareils, groupes) intégrées (D-193), lecteur de la Library en
  fenêtre, zoom, plein écran animé (D-194). Build 0.3.7 lancé le 03/12 à 16 h 18 (sha 16c1f80,
  essais Windows + Mac verts ; `-Mac imac-wifi` : le câble direct `imac` ne répondait pas). Le
  serveur du NAS doit passer en 0.3.7 (`/v1/wait`, clés des autres ordinateurs).
- **Ouvert — « Fill best match » sur le Mac Studio (Tahoe 26.3.1)** : ouvre Quick Access (et
  ramène Cleis devant) au lieu de remplir ; marche sur le Mac mini (Sequoia 15.7.4). Cause
  probable : signature ad hoc (`mac-package.sh`), l'autorisation Accessibilité est liée au
  cdhash et ne vaut plus après une mise à jour bien que la case reste cochée ; sans AX, ni titre
  ni adresse lus, donc aucune correspondance. Essai demandé : retirer Cleis de la liste
  Accessibilité (−) puis le rajouter. Correctifs proposés (choix de l'utilisateur en attente) :
  certificat autosigné stable sur l'iMac, guidage dans l'appli, ou Developer ID (payant).
  Reste à voir : Quick Access qui ramène la fenêtre principale sous Tahoe.

## 03/12/2026 (0.3.6, D-191)
- Archive serveur avec `windows-x64/cleis-server.exe` (serveur Windows sans l'appli) ;
  « Publish my calendar » servi par toute organisation à serveur, info-bulle quand grisé ;
  transitions de la navigation des réglages ; « / » › Social media planning ; icône `database`
  des dossiers médias. Notes `docs/notes/v0.3.6.md`.
- Ajouts du 03/12 dans la même version : tri par en-tête (Vault, Contacts), clic sur le bord
  d'un panneau pour sa largeur d'origine, bouton du panneau dans Calendar › Team.
- v0.3.6 étiquetée sur d46b3de, construite en local en 21 min 44 s (brouillon : 6 fichiers,
  archive serveur avec `windows-x64`). À ouvrir sur un Mac Apple silicon, puis publier.
- Ouvert : refaire l'archive de la 0.3.5 publiée avec le serveur Windows (refusé à Claude : à
  faire par l'utilisateur s'il le veut) ; « project table » : déjà dans « / » (D-153), demander si
  l'utilisateur pensait au menu New page.

## 02/12/2026 nuit (0.3.5 refaite, premier build entièrement local)
- v0.3.5 étiquetée sur 432b15f (D-189, D-190), construite sur le PC (Linux WSL, Windows) et
  l'iMac (deux Mac) par `release.ps1` en 34 min 40 s, contre 58 min à 1 h 58 sur GitHub (durées :
  doc projet `claude/build-ci-versions.md` § 10). L'utilisateur avait publié une pré-version
  v0.3.5 avec les fichiers de b1854a9 : fichiers remplacés par ceux de 432b15f avec son accord
  (le texte de la pré-version n'a pas les trois puces de D-189/D-190, à reprendre si
  l'utilisateur le veut).
- Scripts : attente de la VM WSL d'une autre session, `git fetch --force --tags`, sortie de l'iMac
  vidée et fichiers inattendus refusés, pas de second brouillon pour une étiquette déjà publiée.
- Essais Mac par SSH : limités aux crates hors appli et `cleis-app --lib` (« En suspens » 21).
- Prochaines étapes : ouvrir la version Apple silicon sur un Mac M1 ; certificat auto-signé
  stable sur Mac (Accessibilité gardée d'une version à l'autre) à décider.

## 02/12/2026 soir (D-188, builds locaux)
- Brouillon v0.3.5 complet (6 fichiers) créé le 02/12 au soir : Apple silicon construit sur l'iMac,
  reste repris du flux GitHub 46896608310. À ouvrir sur un Mac Apple silicon, puis publier.
- D-188 : `tools/local/` (check, release, win-build, linux-build, mac-package, detach) ; `tag.yml`
  sans build par défaut ; `licenses.py --target`. Méthode : doc projet `claude/build-ci-versions.md`.
- WSL Ubuntu 22.04 installé dans `C:\MATV_LOCAL\_Outils\wsl` (entrée « Linux » de l'Explorateur
  masquée) ; essais de bout en bout : Linux (serveurs, QNAP, archive) et Windows (11 min 34 s à
  froid) réussis. L'utilisateur a supprimé l'étiquette v0.3.5 (et son brouillon) : la 0.3.5 est
  refaite avec D-189 et D-190.
- Prochaines étapes : secret Google sur le PC, étiquette v0.3.5 (validation), `release.ps1`.

## 30/11 – 01/12/2026 (0.3.0 à 0.3.2 ; 0.3.2 en brouillon le 01/12)
- Maquettes du travail validées (D-147) ; développement commencé, builds d'essai **Windows
  seulement** (demande de l'utilisateur).
- Lot 1 codé (D-148) : `cleis_core::work` (Event, Task, sous-tâches, répétitions, dates,
  « From Cleis »), sortes `event` / `task` du coffre et migration de la table `records`, onglet
  Calendar (`screens/agenda.rs` : semaine, jour, mois, My Tasks, formulaire Event / Task, panneau,
  « + New ▾ »), Paramètres › Calendar, interrupteur Calendar tab. Démo : `--tab calendar
  [--cal week|day|month|month-weekends|tasks] [--menu new-work|event-form|task-form]`. Essai
  de bout en bout `calendar_events_and_tasks`.
- Retouches de l'utilisateur sur le build : « Weekends » avant son interrupteur ; menu de
  « + New ▾ » resserré contre le bouton.
- Lot 2 codé (D-149, même soir) : retouches demandées sur le premier build (poignées
  multi-jours, déplacement des cartes, clic droit, minuteurs, vues gardées), calendrier de
  l'organisation (espace partagé, sortes `reply` / `group` / `mirror`), People et groupes,
  vue Team, cloche et réponses aux invitations, mon calendrier chez les autres. Essais :
  `calendar_events_and_tasks` (e2e), `calendar_shared_with_member` (`tests/org.rs`, vrai
  serveur). Le serveur d'organisation doit passer en 0.3.0.
- Retouches sur le build du lot 2 (D-150) : My Tasks en fenêtre de côté depuis la barre latérale,
  aperçu vivant des cartes glissées, clic droit dans un jour, Ctrl+Z, molette des minuteurs, plus
  de date dans la barre, « from Hugo » retiré.
- Lot 3 codé (D-151) : Library (pages CRDT Loro, arbre par espace, clic droit, New page et
  options des modèles, blocs et « / », emoji, tables et vues, page de ligne, tâches d'une page,
  corbeille, modèles de l'équipe), fusion des pages à la synchronisation (table `merges`) ;
  calendrier : My Tasks sous le petit calendrier, sous-tâches dans un second volet, clic gauche =
  fiche, édition par clic droit. Démo : `--tab library [--lib projects|person|board|calendar|
  project|workflow|grading|social|new|options|context|emoji|insert|trash|templates]`,
  `--tab calendar --cal detail|detail-task`. Essais : `library_pages_and_tables` (e2e), page
  écrite à deux dans `calendar_shared_with_member` (org).
- Retouches et imports (D-152, 30/11) : sections de la Library (organisations puis Private),
  sous-menu du clic droit atteignable, My Tasks agrandi, animations (`ui::Moves`, `move_to`,
  `panel_in`), import JSON de Bitwarden (`import_json`, essai `import_bitwarden_json`), import
  Notion « Markdown & CSV » (`import_notion`, clic droit › Import from Notion…, essai
  `import_notion_export`). Captures ajoutées à `appshots.sh` (`lib-*`, `cal-*`).
- Retours du build 775f7a7 (D-153, 30/11) : texte rendu en saisie (`inline::Rich`), barre sur une
  sélection, tableau simple (`Grid`), Project table en élément de page, New page direct, retour
  arrière sur les pages, glisser (ordre, lien), Ctrl+A, tous les emoji de Windows, My Tasks dans
  le panneau du calendrier. Essai `library_rich_text_and_tables` ; captures `lib-rich`,
  `lib-textbar`, `lib-grid-menu`, `lib-emoji`.
- Retours du build 4a5ec72 (D-154, 30/11) : barre latérale comme le Vault, sections repliables
  (Vault et Library), poignées alignées, aperçus du glisser, modèles créés directement, tables
  (traits, défilement, réglages des champs, clients libres), tableaux simples redimensionnables,
  dépôt de fichiers, tâches avec jour et durée. Essai `library_templates_trash_and_folds`.
- Retours du build 16e866b (D-155, 30/11) : saisie à sa place (boîte XSmall tirée de 4 px),
  « + » qui ouvre le menu dans une ligne nouvelle, clic dans le vide, sélection de blocs par les
  poignées (Maj, Ctrl, Échap) et glisser groupé, Ctrl+D / Ctrl+Maj+flèches, Ctrl+Z par action
  (`lib_change` / `lib_type`), liens collés et appliqués en direct, main au survol des liens,
  lignes collées en blocs, mentions « @ » (contacts, pages, tâches, éléments du Vault), vues
  réordonnées en glissant, survol des tables adouci. Essai
  `library_blocks_selection_mentions_and_links`. Version 0.3.0 lancée en brouillon (toutes les
  plateformes) à la demande de l'utilisateur.
- D-156 (30/11) : petits écrans (calendrier `fit`, barre du haut), Grid · Team toujours visible,
  cartes des mentions au survol, « # » projets et champ Project des formulaires, onglets Library /
  Health réglables (Health éteint par défaut), Health › Change ouvre le Vault, colonne Password,
  transitions (`drop_in`, `Flip`).
- Lot 4 codé (D-157, 30/11) : fichiers de la Library (`screens/lib_files.rs` : morceaux `blob`
  scellés de 4 Mio, téléversement en fond, blocs File, liste d'un dossier et panneau, lecteur
  image / PDF hayro / texte / tableurs calamine / Word, ouverture par le système ou Obview,
  copies temporaires effacées), protection Readable / Encrypted par dossier et Settings › Library
  files. Démo : `--lib files|viewer|viewer-sheet|viewer-doc|protection|uploading`,
  `--tab settings --page files`. Essais `library_files_upload_view_and_protect` (e2e),
  `file_pieces_sealed_bound_and_purged` (store). Reste (D-157 « En suspens ») : copie lisible
  côté serveur, vignettes 3D, vidéo intégrée.
- La 0.3.0 est publiée (construite sur 33410d7) : D-156 et D-157 vont dans la 0.3.1
  (`docs/notes/v0.3.1.md`) ; synchronisation par parts (`PULL_BYTES`, essai
  `big_pulls_come_in_parts`) ; le serveur doit passer en 0.3.1 pour les fichiers.
- D-158 (30/11, retours) : fichiers liés à leurs blocs, dépôt à la position, taille des images,
  /page /folder, titres de lignes en valeur + bouton Page, Tab entre les cases, menu « + »,
  couches From Cleis et tables à dates, dossiers de contacts. Maquettes à valider :
  `design/tools/travail/lib3.py` (Lib-Media, Contact-Types, Contact-AddField).
- Lots suivants : faits en D-160 / D-161 (panneaux, dossiers repliés des listes, ordre des
  onglets).
- D-159 (30/11, soir) : maquettes en code réel à valider sur les captures 1440 × 900 : dossier
  médias (navigateur de fichiers, bloc déplié dans une page ou lien), Collection (ancien Folder),
  types de contact (barre Type, Add a field, Types de la barre latérale), cases de sélection des
  lignes de table, clic dans le vide du calendrier. Essais `media_folder_in_a_page_browsed_and_opened`,
  `contact_types_fields_and_type_bar`, `table_rows_ticked_duplicated_deleted`,
  `calendar_click_in_the_void_closes_the_card`.
- D-160 (30/11, nuit) : types par section et dialogue New type, Email (MAILTO vers un navigateur :
  adresse copiée), photo directe, corbeille et Customize des contacts, panneaux redimensionnables
  (Library, Contacts), sélecteur d'heure en un bloc, animations de dépliage et de dialogues ; fond
  de l'image disque Mac en variante B. Essais `contacts_trash_and_customize`,
  `side_panels_follow_their_edge`.
- D-161 (30/11 – 01/12) : import des contacts en trois étapes (Outlook EN/FR, Google,
  Thunderbird, LinkedIn, vCard Apple ; colonnes inconnues en champs personnalisés), contrôle de
  parité des onglets (`docs/PARITE.md`) et corrections (Ctrl+Z du Vault et des Contacts,
  sélection multiple, corbeille et recherche du calendrier, barres masquables et élargies
  partout, sections et lignes de dossier repliables, onglets réordonnés), mouvement (surlignages
  et contour d'onglet qui glissent, messages, coches, barres latérales), types de contact
  partagés avec l'organisation (`ctype`), icône d'un type, Email sur Mac, icône serveur des
  dossiers médias. Essais `import_contacts_csv`, `parity_undo_pick_trash_search` (e2e),
  `contact_types_shared_with_member` (org), tests de `import_contacts` et `vcard`.
- 01/12 : étiquette v0.3.1 lancée (commit 093a874). Audit complet (D-162,
  `docs/AUDIT-2026-12-01.md`) : textes traduits (erreurs, kit d'urgence, page de connexion),
  tailles, Ctrl+D / Suppr / rétablir dans le calendrier et la Library, annulation globale de la
  Library, Linked d'un contact (événements, pages), recherche dans le texte des pages, export
  Markdown. Va dans la 0.3.2 (`docs/notes/v0.3.2.md`). Lots B1–B4 et options Outlook / Teams à
  décider.
- 01/12 (suite) : 0.3.1 publiée. D-163 : Outlook / Teams (Graph, lecture et écriture),
  abonnements .ics, publication de mon calendrier (serveur), export .ics ; maquettes dans l'appli
  envoyées (`subscribe`, `settings-outside`, `form-calendar`, `form-teams`,
  `--cal detail-outlook`) ; essais `outside_calendars` (e2e) et
  `outlook_calendars_read_and_written` (cloud, faux Graph). Move to › dans la Library. Reste :
  maquettes Library (B1) et sélection multiple du calendrier.
- 01/12 (suite) : D-164, maquettes de la Library dans l'appli, étapes A et B : champs Tags,
  E-mail, Phone, Created, Last edited, Relation, Rollup ; vues Gallery, List, Timeline
  (`--lib fields|relation-pick|projects-add|rollup-settings|gallery|list|timeline`). Essai
  `library_new_fields_and_views`. Validées le 01/12 ; ensuite étapes D, C, E.
- 01/12 (suite) : D-165, Google Calendar (lecture, écriture, Meet, réponses ; essai
  `google_calendars_read_and_written` contre un faux Google), section Accounts (Outlook + Google,
  menu Connect avec l'adresse de l'organisation), couleur des agendas (Default, palette, roue ;
  modifiable dans Settings), From Cleis replié par défaut, barre latérale du calendrier qui
  défile. Captures : `settings-connect`, `settings-colour`, `settings-wheel`, `subscribe-wheel`,
  `--cal detail-google`. À faire par l'utilisateur : droits Google sensibles + vérification.
- 01/12 (suite) : D-166, maquettes D-165 validées ; corbeille du calendrier retirée (Suppr
  efface, Ctrl+Z), From Cleis en volet fin (flèche haut / bas), Going? ajusté, tables de projets
  No. › Project › Client sans Type. Suite : Library étapes D, C, E.
- 01/12 (suite) : D-167 (barre latérale de la Library pleine hauteur, extraits de recherche,
  sélection multiple du calendrier) et D-168 (rétroliens, commentaires, historique des versions,
  export PDF, pleine largeur, champ ID ; essai `page_links_comments_versions_and_ids`).
  D-169 : panneaux qui sortent en glissant, fenêtre de côté du calendrier qui change de largeur,
  croix d'effacement de toutes les recherches, contour 1 px, glisser des onglets à la position du
  pointeur, Columns qui se referme. D-170 : connexion Microsoft / Google sans navigateur ouvert
  d'office (Custom folder, Connect my calendar too, Continue), ce que garde chaque place
  (« Kept here », pastille Partial). D-171 : colonnes, sommaire, signet, équation (RaTeX),
  bloc synchronisé, aperçu d'une page liée ; essai `columns_formulas_bookmarks_and_synced_blocks`.
  Tout ce qui était prévu pour la 0.3.2 est fait ; reste la validation des maquettes D-170 /
  D-171 et l'étiquette.
- 01/12 (fin) : demandes du 01/12 faites, 0.3.2 lancée en brouillon. D-172 (place qui tient
  un autre coffre : fusion, remplacement, copie en ligne), D-173 (stockage : pas de relecture
  d'une place inchangée, fichiers de la Library à côté du coffre, historique réduit à 90 jours),
  D-174 (NAS par WebDAV, noms des places et de la création d'organisation), D-175 (espaces en
  bout en bout par défaut), D-176 (réglages réorganisés avec sous-sections, Devices du coffre,
  totaux sans Off / Pending), D-177 (presse-papiers vidé après le collage, plusieurs comptes par
  app), D-178 (violet par défaut, README illustré). À essayer sur les machines de
  l'utilisateur : collage unique (Windows, macOS), NAS réel. D-179 : retouches du soir et
  rappel des renouvellements annuels. Prochaine : 0.3.3, transfert d'une organisation vers un
  autre serveur (maquette d'abord).
- Logo sombre v7 (30/11, `design/tools/logo.sh`). Image disque Mac : maquettes 51c (variante a,
  étape 1 « Allow Cleis » + note « No button? ») et 51f (variante b, « Open Cleis once, then allow
  it ») ; Apple ne montre Open Anyway qu'après une première tentative d'ouverture (support
  102445). En attente du choix de l'utilisateur, puis `design/tools/dmg_background.py`.

## 01/12/2026 soir (0.3.3 en cours)
- D-180 : « Full width » (et « Header row ») en case à cocher, menu laissé ouvert ; commentaires
  placés par « / » › Comments (aucun par défaut ; une page déjà commentée les garde en pied) ;
  plusieurs comptes d'une app liés par ressemblance (même nom ou même site qu'un compte lié).
  Essais `full_width_box_and_comments_block`, `several_accounts_for_one_app` (cas « Riot - EU »),
  `autofill::tests::another_account_of_a_linked_app`. Captures `lib-context-page`,
  `lib-comments`.
- D-181 : maquette 54, déplacer une organisation (Settings › Server › Move) : captures
  `move-entry`, `move-where`, `move-copy`, `move-switch`, `move-notice`. À valider avant le code.
- Charte : version du 01/12 (autre compte) remise dans le document du projet.

## 02/12/2026 fin de matinée (D-185)
- Maquette 54 validée : déplacer une organisation d'un serveur à un autre est codé (copie du
  fichier du serveur, `restore` sur la nouvelle place, `move-out` sur l'ancienne, les applis
  suivent). Reste : vers / depuis un dossier partagé.
- E-mail obligatoire pour rejoindre ou créer une organisation à serveur (quand l'invitation n'en
  donne pas). Filtres des Contacts, flèches des menus du formulaire Task, visages en vue Team.

## 02/12/2026 matin (maquettes 55 validées, D-184)
- Maquettes 55 (cohérence) publiées sur le canevas, validées : Columns en menu partout, Customize
  des Contacts, corbeille commune, Health / Activity dans le cadre de Settings, New page compact
  ou étendu. Codé avec les demandes du matin (pleine largeur, icônes Cleis, saisie à choix au
  clavier, volets animés, cartes de même hauteur, volet Team, assignation par défaut, rectangle
  de sélection, total sans abonnement None, carte Change). Détail : D-184.
- Vérifié : format, clippy, essais de `cleis-core` et `e2e` ; les essais `org`, `cloud`, `lang`
  et ceux du serveur passent par la CI (disque du conteneur trop plein pour les relier ici).
- Restent : « En suspens » 18 (maquette 54) et 19 (filtres des Contacts, flèches du formulaire
  Task) ; essais e2e des nouveautés à écrire.

## 02/12/2026 nuit (corrections de l'audit, D-183, 0.3.3)
- Lots A à E de `docs/AUDIT-2026-12-02.md` corrigés en autonomie (demande de l'utilisateur),
  vérifiés lot par lot (format, analyse, essais, captures EN/FR/1100×700) ; Reminders se replie
  comme From Cleis (demande de 01:57). Détail et choix : D-183. Brouillon 0.3.3 lancé.
- Restent (maquette d'abord) : « En suspens » 18 de DECISIONS.md.

## 02/12/2026 (audit, D-182)
- Audit complet du commit `30ceb6c` : `docs/AUDIT-2026-12-02.md`. Un bloquant (« Move… » visible,
  assistant non codé), 6 constats élevés (chevauchements en petite fenêtre, export Markdown /
  PDF incomplet, blocs sans cible), puis mise en page, logique, animations, texte, charte.
- Aucun correctif dans l'appli : lots A à E proposés, en attente du choix de l'utilisateur.
- Outils : `appshots.sh` complété, démo française de la Library réparée, essais
  `audit_every_slash_tool` et `audit_every_menu_line`.

## 29/11/2026 (après le brouillon 0.2.5)
- Conception proposée pour Calendrier, Tâches, Réunions, Projets, Pages :
  `docs/CONCEPTION-travail.md` (socle commun d'objets scellés reliés par `ObjectRef` /
  `PersonRef`, rétroliens calculés sur l'appareil, fusion champ par champ, pages en CRDT).
  Cible : **version 0.3.0** (D-141). Cinquième tour (D-146) : bouton New d'un seul clic, Create
  invite, groupes Team détaillés, clic droit de la Library. Quatrième tour (D-142 à D-145, § 14) : couleur des cartes au
  choix, « + New | ▾ », tâches à plusieurs, Vault replié et emoji (maquettes 54a–54c).
  Troisième tour (D-133 à D-140, § 13) : onglets réglables, panneaux, My Tasks, une fenêtre
  événement/tâche, cloche, protection par dossier, lecteurs de fichiers, Health → Vault.
  Second tour le même jour (retours : trop dense, couleurs) : D-128 à D-132, § 12 de la conception,
  22 écrans refaits ou nouveaux (calendrier en cartes sans heures, bibliothèque, fichiers), à
  valider. Maquettes sur le canevas https://claude.ai/artifact/NnZejvDHRFYBXkP13heQfe
  (générées par des scripts Python hors dépôt, dans le conteneur de la session). En attente : validation des maquettes et choix
  de l'utilisateur (§ 11), puis décisions D-128+ et étape 0 (socle `ObjectRef`).

## 28/11/2026 soir (0.2.5 en préparation)
- 0.2.4 publiée par l'utilisateur. Version passée à 0.2.5.
- D-116 : fenêtre du .dmg (maquette 51c validée) construite par dmgbuild ; à vérifier sur un Mac :
  disposition, raccourci Privacy & Security.
- D-117 : Mac — remplissage off par défaut, ligne Accessibilité qui clignote, lecture par
  l'Accessibilité (titre, adresse, champs), Quick Access en panneau qui se ferme, plantage Touch
  Bar contourné (rapports de l'utilisateur : ProtonVPN, LinkedIn dans Brave).
- D-118 : Hello / Touch ID demandé tout seul quand Cleis verrouillé passe devant ; remplissage
  possible verrouillé (Hello puis reverrouillage). Couleur d'accent pour le texte sélectionné.
- À essayer sur le Mac de l'utilisateur : tout D-116 à D-118 (aucun Mac ici ; la CI compile
  macOS au build).
- Retours sur le build d'essai 0.2.5 (même jour) : Fill best match ouvrait Cleis et Quick Access
  (Quick Access ne prend plus le premier plan ; après Touch ID / Hello, l'appli visée repasse
  devant) ; connexion en deux pages sur Mac (champ illisible dans un navigateur : on cherche le
  mot de passe au lieu de taper Entrée ; Accessibilité de Chromium activée à la création du
  pilote) ; marge à droite de la barre du haut sur Mac.
- Maquettes 52 et 53 validées et codées : D-119 (inspecteur essentiel, Add a field, License keys,
  colonnes par défaut, total mensuel / annuel, reclic qui désélectionne), D-120 (Renew soon
  automatique), D-121 (plusieurs abonnements), D-122 (date de renouvellement qui avance seule),
  D-123 (éléments de même nom regroupés, réglage). Essais : `deselect_and_total_period`,
  `subscriptions_and_groups`, License keys dans `recovery_keys_and_trash_menu`, Add a field dans
  deux essais existants.
- Retour sur le build 8ffd3d6 : tout fonctionne, sauf sur Mac le mot de passe qui attendait un
  second appui (D-124, corrigé) ; Renew soon à 7 jours (mensuel) / 21 jours (annuel) (D-120).
- Retour sur 53ff121 : mot de passe vide sur Mac (une et deux pages) : Secure Input, le mot de
  passe est maintenant collé (D-125). Build d'essai Mac Intel seul demandé ; après validation de
  l'utilisateur : étiquette v0.2.5 et brouillon.
- 29/11 : Mac relié à la session (dossiers Applications, Téléchargements, Documents/Cleis,
  ~/Library/Logs/Cleis). Le journal (D-126) a donné la cause : Brave ne montrait pas son arbre
  d'Accessibilité (D-127, corrigé). Build Mac Intel d'essai dans Documents/Cleis.
- 29/11 : remplissage Mac validé par l'utilisateur (journal propre sur g2a.com : une page, un seul
  envoi). Étiquette `v0.2.5` posée sur 2e4e9d4 par `tag.yml` ; brouillon construit (setup Windows +
  .sha256, deux .dmg, archive serveur, SHA256SUMS). Reste : publication par l'utilisateur, essai
  rapide sur Windows (mode Paste), essai de la connexion en deux pages sur Mac avec ce build.
- (ancien) Prochaine étape : build d'essai (Windows + macOS) dans `D:\.PRJCT_Perso\Dev\Cleis\builds\`,
  puis étiquette v0.2.5 après validation de l'utilisateur.

## 28/11/2026 (retours sur la 0.2.4, avant brouillon)
- Maquettes 50 (D-113 à D-115) : étiquettes de connexion avec un autre compte (proposition B,
  Google rouge orangé, roue pour une couleur à soi, pas de lien), recherche d'un mot de passe dans
  Health, Sync & backups de chaque organisation (5 sauvegardes + Show more, corbeille au survol).
  Corrigé au passage : confirmer une question cliquait aussi la ligne sous le bouton (voile sans
  `occlude`). 3 essais de bout en bout nouveaux.
- API Google Picker activée par l'utilisateur. Étiquette `v0.2.4` posée sur 28f96f2 par `tag.yml`
  (validation de l'utilisateur) ; brouillon construit : setup Windows (+ .sha256), deux `.dmg`
  macOS, archive serveur, SHA256SUMS (empreintes identiques à celles de GitHub). Reste :
  publication par l'utilisateur ; essais sur Windows et Mac (étiquettes de connexion, recherche
  Health, sauvegardes d'organisation, dossier Google Drive choisi).
- Remplissage : le focus lu trop tôt après Tab (navigateur) faisait croire à une connexion en deux pages
  (Maj+Tab, Entrée, formulaire envoyé sans mot de passe). Désormais : focus relu jusqu'à 600 ms, puis
  recherche du champ mot de passe de la page (UI Automation, `focus_password_field`) ; seule une page
  sans champ mot de passe est en deux pages ; sans recherche possible, rien n'est envoyé. Un seul
  remplissage à la fois : un second appui interrompt l'attente du premier et reprend là où il s'est
  arrêté (les deux tapaient la même adresse lettre à lettre).
- Raccourcis globaux : `global-hotkey` ne garde que le premier gestionnaire d'événements (`OnceCell`) ;
  changer un raccourci le rendait muet jusqu'au redémarrage. Un seul gestionnaire, une route mise à jour.
- Maquettes 49 validées et codées (D-110, D-111) : plusieurs emplacements (principal + copies),
  dossier choisi dans OneDrive (liste dans Cleis) et Google Drive (sélecteur de Google), filtres
  Show, préférences en trois cartes, sauvegardes (5 + Show more, suppression), départ refusé au
  seul invitant. Essais : 244 réussis. Reste à l'utilisateur : activer l'API Google Picker.
- Maquettes 49a à 49m envoyées (filtres Show, lignes de dossier, Préférences réordonnées, places de
  synchro principale + copies, sauvegardes, dossier Drive / OneDrive, départ refusé du seul invitant).

## 28/11/2026 (branche unique)
- D-106 : tout le travail sur `main` (feat/full-app fusionnée) ; étiquette, notes et build d'essai par
  déclenchement des flux sur `main`. Branches `feat/full-app` et `build/full-app` : à supprimer par
  l'utilisateur sur GitHub (suppression refusée par le proxy).
- D-107 : macOS Apple silicon + Intel dans chaque version (dépôt public, minutes gratuites), ordre
  serveurs > Windows > Apple silicon > Intel. Zips macOS de la 0.2.4 construits sur `main` (même code
  que l'étiquette fc43e3d) et remis à l'utilisateur pour le brouillon.
- D-108 : version réduite à setup Windows (+ .sha256), 2 zips macOS (avec `server/`), archive
  serveur, SHA256SUMS. Brouillon 0.2.4 refait : ancien brouillon et étiquette supprimés par
  l'utilisateur, `v0.2.4` reposée sur bbf6f57 par `tag.yml` ; 6 fichiers, empreintes vérifiées contre
  celles de GitHub. Reste : publication par l'utilisateur ; essai sur Mac (aucune machine ici).
- D-109 : macOS en `Cleis.app` signée ad hoc dans un `.dmg` par architecture (au lieu des zips de
  programme nu). Brouillon 0.2.4 à refaire une troisième fois pour remplacer les zips (l'utilisateur
  supprime brouillon et étiquette, puis `tag.yml`).

## 28/11/2026 (version 0.2.4)
- D-105 : maquettes 48a à 48l validées puis codées (lignes de dossier, recherche effaçable, menu de
  type, téléphones au format du pays, calendrier des anniversaires, icônes de dossier, période du prix,
  barre de défilement, clic molette, Fill best match par le site, connexion en deux pages) ; corrections
  des colonnes partagées, du clic au bord des cases, des colonnes hors fenêtre. Brouillon v0.2.4 lancé
  à la demande de l'utilisateur (« lance le build et fais le draft »), à publier par lui.
- À essayer sur Windows : connexion en deux pages réelle (Google, Microsoft), clic molette, barre de
  défilement, icônes de dossier d'organisation.

## 27/11/2026 (version 0.2.3, branche `feat/full-app`)
- Retours sur la 0.2.2 (D-81 à D-87) : accent bronze, « New password », cadenas ouvert, survol des onglets,
  réglages sans phrases ; maquettes 37a à 37o et 38 validées et codées : dossier nommé sur place, traits
  entre en-têtes, point de connexion, Start in par onglet, raccourcis par coffre en un seul onglet, menu du
  champ mot de passe, suppression des sauvegardes et du compte, PIN du coffre (Argon2id + DPAPI),
  connexion GitHub par code (application OAuth « Cleis »), Paramètres › Shortcuts.
- Constat : le mot de passe maître et les éléments vus après l'installation de la 0.2.2 étaient le coffre
  d'essai du PC (`%APPDATA%\matv-studio\Cleis\data`), l'installateur n'en porte aucun.
- Essais : 194 réussis (dont 9 nouveaux de bout en bout), clippy, fmt.
- À essayer sur Windows : PIN (DPAPI réel), Windows Hello, connexion GitHub réelle (code sur
  github.com/login/device), clic droit sur le champ mot de passe.
- Suite du 27/11 (D-88 à D-90, maquettes 37p à 37r) : clic droit sans ouverture (ligne cernée), PIN de
  l'organisation en cases (longueur envoyée par le serveur, saisie admin dans le dialogue 37f), trousseau
  macOS pour le PIN et « Rien », GitHub sans coffre au premier lancement (« Create my vault »). Docs et
  builds rangés aussi dans `D:\.PRJCT_Perso\Dev\Cleis\` (pont du bureau : écriture seulement, pas de
  déplacement ni suppression).
- Soir du 27/11 (D-91 à D-95, maquettes 39 et 40 validées) : retour / avance à la souris, page
  « Account » unique (Security et Profile repliés, 2FA, Revoke access, Delete account), « Password »,
  premier écran en deux temps (options seules puis « Unlock with » ; GitHub sans coffre → création
  directe, avec coffre → ouverture sur la même carte ; le dialogue 37r est retiré), pastille du compte en
  haut à droite, un seul bloc Sync, onglet du coffre personnel seulement avec une organisation, survols
  des boutons visibles avec le bronze.
- Fin du 27/11 (D-96, D-97) : sans mot de passe, plus de clé de récupération imposée ; la clé du coffre est
  gardée dans le compte (`vault.key`) et un nouvel ordinateur ouvre le coffre en se connectant ; premier
  écran : organisation → « Unlock with » après l'invitation vérifiée, tête « Sign in » sans survol.
  GitHub App décidée (maquettes 41a-41b envoyées), à coder quand l'application existe.
- D-103 : Microsoft multi-locataire par `common` (comptes perso et pro de tout locataire).
- D-104 : coffre synchronisé dans OneDrive (dossier d'application) ou Google Drive (appDataFolder),
  connexion par le navigateur (PKCE, 127.0.0.1), depuis Account ou le premier écran ; Revoke access ;
  e-mail du profil facultatif même avec une organisation. Applications Microsoft et Google publiées,
  pages matv.app/cleis faites. À essayer sur Windows : compte Microsoft perso, compte de l'entreprise,
  compte Google (création, nouvel ordinateur, révocation). Rien ne part en brouillon de version avant
  la validation de l'utilisateur (validée le 27/11 : brouillon v0.2.3 préparé sur d8a229f, étiquette
  posée par `tag.yml`, à publier par l'utilisateur). Preuve d'identité Google / Microsoft d'un serveur d'organisation
  (D-63) : gardée, essai réel plus tard (demande du 27/11).
- Retours du 27/11 après la 911cfc3 : « Unlock Cleis with » (D-98), choix de l'ouverture passant sous
  le libellé quand la ligne est trop courte (débordait en français), carte « Sign in » cliquable et
  survolée en entier quand elle peut l'être (boutons des fournisseurs gardant leur clic), trait d'accent
  de la poignée de colonne posé sur le trait gris. Maquettes 41 validées (code en attente de la GitHub
  App). Dépôt `cleis-vault` supprimé par l'utilisateur.
- D-98, D-99 codés (maquettes 42a à 42l validées) : accès à l'organisation (« Accessing <org> » :
  mot de passe, PIN ou Windows Hello / Touch ID, redemandé après un délai ou l'inactivité ; dossier
  partagé vérifié par chaque appli), plus aucune règle de l'organisation sur l'ouverture de Cleis, logo
  de l'organisation (carte d'authentification, haut à droite dans son coffre), suppression du serveur par
  le Super Admin, Touch ID sur Mac, couleurs d'accent atténuées, Import & export et Encryption séparés
  entre coffre personnel et organisation.
- À essayer sur Windows : Windows Hello pour l'accès à l'organisation ; sur Mac (quand l'appli Mac sera
  construite) : Touch ID.
- D-100 (maquettes 43a, 44, 45 validées) : cases enregistrées en les quittant, plus de perte du clavier
  au rechargement ; créations dans l'organisation affichée ; Contacts en sections avec Uncategorized ;
  Health › Change par une carte ; raccourcis en grille.
- D-101 (maquettes 41, 46a à 46f validées) : GitHub App « cleis-sync » (création / installation du dépôt
  guidées, jeton renouvelé), profil de Cleis depuis l'avatar (photo, nom, e-mail envoyés aux
  organisations), droits par espace (Access, Edit, Show passwords), bouton d'ouverture de la colonne
  Website, raccourcis en case éditable, table qui défile en largeur.
- À essayer sur Windows : connexion GitHub réelle avec la GitHub App (création du dépôt sur la page
  préremplie, installation sur `cleis-vault` seul, reprise automatique), renouvellement du jeton après 8 h.
- D-102 (maquettes 47a à 47g validées) : onglet actif au-dessus du survol voisin, retour de la table à
  sa largeur, animation des contacts, clic droit sur la corbeille, création d'organisation en deux choix
  (rien par défaut), codes de récupération (section et colonne), import par département, colonnes
  inconnues dans Notes, identifiants multiples.
- Notes pour plus tard (demandes du 27/11) : calendrier pour gestionnaires de prod et employés (tâches,
  disponibilités) synchronisé avec Outlook (adresses et calendriers Outlook → Cleis) ; section « pages
  privées » pour construire pages et notes comme Notion ; changelog en anglais seulement sur les brouillons.

## 26/11/2026 (suite : version 0.2.2 en cours, branche `feat/full-app`)
- v0.2.1 : brouillon prêt (étiquette posée par Actions, D-77), à publier par l'utilisateur.
- Fait : coin de l'onglet actif d'un seul tracé, survol des onglets, sens de l'animation des
  onglets, transition de dossier, logo clair partout + réglage, menu clic droit des contacts,
  alignements au pixel (hauteur de ligne 18 px, anneau d'accent 30 px), charte mise à jour
  (projet claude.ai, section 10), roue chromatique (36), photo d'un contact (36e, vCard PHOTO),
  code PIN d'organisation (36g/36h, D-79), création d'une organisation sur le NAS / cet ordinateur
  / un dossier partagé (36f, 36i, D-78) : `nas.rs` (SSH, QNAP .qpkg, systemd, simple),
  `packaging/qnap/` + CI (serveur musl x64 / arm64, paquets QPKG), `cleis_server::local` (API
  rejouée), `folder_org.rs` (opérations signées dans le dossier, copie locale).
- NAS de l'utilisateur : QNAP TS-863U-RP, AMD GX-420MC (x86-64), QTS 5.2.11, pas de Container
  Station : le paquet .qpkg (App Center) est la voie retenue, sans Docker.
- Aussi : SFTP comme dossier partagé (`folder_store.rs`), compte (36b–36d, D-80 : GitHub ;
  Microsoft / Google grisés jusqu'à l'enregistrement OAuth), installateur portant Cleis Server pour
  NAS (`server/`), version 0.2.2, notes `docs/notes/v0.2.2.md`.
- Étiquette v0.2.2 posée sur f2f79b3 (D-77) ; brouillon « Cleis v0.2.2 » construit (installateur,
  serveurs Linux, binaires et .qpkg pour NAS), à publier par l'utilisateur. Reste : essais réels
  (création sur le QNAP par SSH, dossier SharePoint).

## 26/11/2026 (version 0.2.1 en préparation, branche `feat/full-app`)
- v0.2.0 publiée par l'utilisateur. Mises à jour depuis GitHub (D-74), installateur Windows et une
  seule copie de Cleis (D-75), barre du haut propre à Cleis (Windows : contrôles cliquables).
- Lot A (retours d'essai) : erreurs lisibles, boutons de fenêtre à la charte, clic dans le vide qui
  désélectionne, « × » des panneaux, « Saved » 1,5 s, section « My vault ».
- Lot B (maquettes 35 à 35k validées) : barre latérale en sections, raccourcis par coffre ; menus
  du clic droit dans le vide ; tris dont « My order » ; glisser-déposer (élément → dossier, dossiers
  et éléments réordonnés) ; largeur des colonnes ; mode Personnaliser ; calendrier des dates ;
  ouverture de Cleis par mot de passe, Windows Hello ou rien, clé de récupération, règle de
  l'organisation (D-76) ; animations courtes (aucune si Windows les coupe).
- Nouveau logo (clair / sombre) : appli, exécutable, installateur, zone de notification.
- Essais : 21 + 28 de bout en bout + 4 organisation dans `cleis-app`, plus les crates.

## 25/11/2026 (organisation, branche `feat/full-app`)
- `cleis-server` (D-59) et `cleis-net` (client HTTPS épinglé) : invitation, connexion par clé de compte
  et code, droits par rôle, versions, journal signé et chaîné, révocation, rechiffrement, sauvegarde /
  restauration, rotation du certificat.
- Coffre : espaces d'organisation dans le fichier, hors des copies personnelles ; envoi / réception des
  lignes scellées, rechiffrement préparé puis appliqué.
- Appli : rejoindre au premier lancement ou par Settings › Organization ; pages Members, Security
  policy, Encryption, Server, sauvegardes de l'organisation ; onglet Activity ; dialogues invitation,
  code, nouveau rôle, nouvel espace, rechiffrement, code demandé par le serveur. Maquettes ajoutées :
  01c, 05b, 07b–d, 24, 25. Démo : organisation fictive (`--demo`, `--no-org` pour la page de jonction).
- Essais : protocole complet sur TLS réel (`crates/cleis-server/tests/flow.rs`) ; scénario à deux
  fenêtres admin / membre contre un vrai serveur (`crates/cleis-app/tests/org.rs`).

- Suite (D-60) : rôle Super Admin (transfert, ajout, au moins un), clés de sécurité retirées, pages
  Profile, Devices, Spaces (renommer, supprimer). Maquettes 07 mise à jour, 07e, 26–28. Captures en
  thème sombre seulement.

- Suite (D-61 à D-63) : espaces réservés (Super Admin), dossiers personnels, serveur universel
  (services Linux / Windows / macOS, Docker, configuration, sauvegardes automatiques), création
  d'une organisation depuis l'appli (serveur sur cet ordinateur ou commandes pour une autre machine).
  Maquettes 25b, 24b. Essai `organization_hosted_here` (lance le vrai `cleis-server`).

- D-64 : deuxième étape de connexion par e-mail, SMS, Google, Microsoft (serveur et appli, essais
  `second_steps` et `sms_second_step`).

- D-65 : places GitHub (jeton) et SFTP, restauration depuis elles, copies des sauvegardes de
  l'organisation.

- D-66 : déverrouillage par Windows Hello / Touch ID.

- Audit complet fait : `docs/AUDIT-2026-11-25-complet.md` (1 critique, 8 élevés, 28 moyens,
  31 faibles).

- Corrections (D-67, D-68) : droits délégués à l'Admin ; S-1, S-4, S-5, S-8, S-10, L-1 à L-5, L-7,
  L-8, L-12 ; menus contextuels (clic droit), raccourcis de l'élément, confirmations, Échap (U-1,
  U-2), nom « Two-step verification » (U-4). Maquettes 07f, 08b, 32–34b validées.

- D-69 : onglets de coffre (Preferences › Vaults), plusieurs organisations par coffre, filtre de
  coffre dans Health (maquette 32e). Build Windows : branche `build/full-app`.

- D-70 : fin de l'audit complet (sécurité, logique, interface, scripts, CI, docs), sauf cinq
  points à trancher par l'utilisateur (« En suspens » 10 à 14 de DECISIONS.md). Version 0.2.0
  préparée (pas d'étiquette : pas de version tant que l'audit n'est pas fini).

- D-71 à D-73 : choix de fin d'audit faits (biométrie retirée, sauvegardes du serveur en clair
  sans restriction, élagage hebdomadaire de la branche GitHub, fonctions non faites retirées) ;
  interface traduite en français (langue du système au premier lancement, réglable dans
  Preferences, captures `UI_LANG=fr design/tools/appshots.sh`). L'audit est terminé.

## Prochaines étapes
Mises à jour le 18/12/2026 (D-300). Faits et confirmés par l'utilisateur : textes français,
essais macOS, déplacement vers ou depuis un dossier partagé, serveur sur le NAS puis sur Windows,
essais sur ses machines, clé de signature des mises à jour, listes virtualisées.
1. D-300 (maquette 93 validée le 18/12, sur les deux canevas) : fait le 18/12 dans Cleis et
   Seamline (commits de `main`, CI à suivre). Cleis dépend de Seamline par `rev` (commit
   3417a4d) tant que l'étiquette v0.5.5 n'est pas posée ; l'utilisateur lance étiquette et
   builds sur sa machine. Ensuite : remettre `tag = "v0.5.5"` dans le `Cargo.toml` (les
   quatre dépendances et le `[patch.crates-io] sspi`), commit « Version 0.5.4 ».
2. D-300 : ligne Stack de Sync & backups et carte « On the server » de la page Stack de
   l'organisation (maquette 93, items 2 et 12) faites dans Cleis : elles lisent `Storage.stack`
   (Seamline 0.5.5, donné dès que `<données>/Stack` existe) et se montrent dès que le serveur
   tiendra le Stack (point 3).
3. D-300 : Stack de l'organisation écrit et relu par le serveur dans son dossier de données
   (Seamline d'abord ; dossiers Readable non chiffrés de bout en bout, choix de l'utilisateur).
4. Canevas : copie faite (feuille de styles et images ré-attachées sur le nôtre, 20 anciens
   fichiers retirés) ; chaque maquette validée va sur les deux (D-300).
5. Retirer le code des écrans Billing (facturation passée à Reelin, « En suspens » 22).
6. Application téléphone : rien sur le disque pour une organisation sur serveur (D-299), vrai
   téléphone, iOS.
7. Utilisateur : vidéo de la vérification Google ; coffre abîmé d'un Mac de l'équipe (lundi
   21/12).
8. Mis de côté : Sign-in methods (va changer, « En suspens » 23) ; onglet Mail (maquettes 89).

## Historique

### 25/11/2026 (suite, branche `feat/full-app`)
- Essais Windows en pilotage d'écran (builds `651fe04` → `3558b4d`) : Quick Access sur le bon écran et
  au clavier (plus d'Alt simulé : touche F22 factice comme Chromium), remplissage identifiant + mot de
  passe validé sur le formulaire d'essai (`design/tools/autofill-form.hta`, lancé par
  `ouvrir-formulaire.bat`), garde-fou : rien n'est tapé dans un bouton ou un menu, masque Alt (0xE8)
  après un raccourci. Icône de zone de notification : fermer cache, un clic rouvre.
- Fonctions ajoutées (D-54 à D-58) : menu Colonnes + champs personnalisés ; import CSV en 3 étapes ;
  filtre et vue Cartes du coffre ; contacts (édition, dossiers, étiquettes, Merge & fix, vCard) ;
  Sécurité (code à l'ouverture + codes de secours, verrouillage après inactivité, presse-papiers,
  mot de passe maître) ; synchronisation par dossier (OneDrive / Google Drive par leur appli, partage),
  sauvegardes datées, export, kit d'urgence PDF, restauration au premier lancement ; santé par espace
  avec corrections ; préférences (devise, vue de départ) ; icône de zone de notification et ouverture
  à la connexion.
- 101 essais (dont 12 de bout en bout).


### 25/11/2026
- Apparence : sombre, accent Ochre `#e0a93b` (D-51 ; teinte approfondie calculée en clair), étendue
  « Étendue » ; pastilles et étendue réglables dans *Preferences* ; menu « Sync & backups » unique.
- Audit avant build : `docs/AUDIT-2026-11-25.md` (corrections : NFC du mot de passe maître, création
  atomique, effacement des clés, générateur, formules bornées, imports Excel/Notion/Outlook).
- Remplissage (D-53) : crate `cleis-autofill` (raccourcis globaux, fenêtre au premier plan, adresse de
  l'onglet par UIA, remplissage UIA ou frappe, collage), Quick Access (écran 17), réglages Autofill
  complets (méthode, vitesse, raccourcis enregistrables, applis liées), Ctrl+L / Ctrl+F.
- 77 essais. Premier build Windows : workflow `release.yml` (portable zip, brouillon de version).


### 24/11/2026
- Maquettes : 21 écrans × 2 thèmes (coffre, colonnes, premier lancement, déverrouillage, 2FA, sécurité,
  membres, politique, chiffrement, rechiffrement, journal, santé, sauvegardes, import, préférences,
  remplissage, Quick Access, contacts, fusion des doublons). Validées sauf Contacts (20, 21).
- Code :
  - `cleis-crypto` : 12 tests (NIST AES-GCM, RFC 9106, 7748, 8032).
  - `cleis-core` : 27 tests (RFC 6238, 4226, vCard 2.1/3.0/4.0, import Notion, formules, journal
    signé et chaîné, doublons, santé, générateur).
  - `cleis-store` : 6 tests (aller-retour chiffré, aucun texte en clair dans le fichier ni le WAL,
    corbeille, changement de mot de passe, enregistrement déplacé rejeté).

- Appli GPUI (`cleis-app`) : premier lancement (création du coffre), déverrouillage, coffre (barre
  latérale, recherche, tableau virtualisé fidèle à la maquette 01, inspecteur, copie avec effacement du
  presse-papiers, générateur, favoris, nouvel élément), contacts (lecture), santé, réglages (Préférences :
  thème, onglets ; Sécurité : presse-papiers ; Remplissage : interrupteurs). 2 essais e2e.

