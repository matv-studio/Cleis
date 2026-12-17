# Cleis sur téléphone et tablette — document de développement

Tenu à chaque échange sur l'app téléphone, pour que rien de ce qui a été dit ne se perde. Les
demandes de l'utilisateur sont notées telles quelles (date, heure), puis ce qu'elles
impliquent. Maquettes : canevas « Cleis — maquettes », page « 78 Téléphone » (lot 78) ;
scripts `gen78.py` (78a-d) et `gen78b.py` (78e-n) de la machine de Claude (pas dans le dépôt).

État : **maquettes 78 validées (15/12), développement commencé en GPUI** (D-282, crate
`crates/cleis-mobile`), en pause le 15/12 de 16:55 à 19:55, repris à la demande (« en attendant continue le téléphone »). Pas dans les versions livrées tant que l'utilisateur ne le demande pas.

## 1. Demandes de l'utilisateur

| Date | Demande | Suite |
|---|---|---|
| 13/12/2026 02:48 | « fais les maquettes pour l'application version téléphone » (pendant le build 0.4.6) | 78a-d |
| 13/12/2026 21:09 | « va plus loin sur les template téléphone stp, plus d'écrans et trouve une autre façon d'afficher les filtres, comment sont affichés les espaces ? Il va y avoir bcp de problématiques posés et qui ne sont pas répondus » | 78e-m |
| 13/12/2026 21:22 | « J'aime pas les filtres dans les bulles » ; bouton filtre et dossiers / espaces en bas, le clic ouvre un menu de sélection qui se déroule depuis le bas | 78a, c, e, f, g, i, j, l refaits |
| 13/12/2026 21:22 | « j'aime bcp 78g, le swipe pour afficher les actions rapides. Il faudra pouvoir les personnaliser dans les settings » ; tenir un doc de dev de ce qui se dit | 78n ; ce document |
| 13/12/2026 21:31 | Filtres et dossiers « en dessous de Vault, Contacts, Calendrier, Library, More dans l'espace en dessous », bouton plus fin que normal | Boutons fins sous les onglets (§ 3.2) |
| 15/12/2026 12:52 | Sur un écran sans les deux boutons fins, la bande des filtres / espaces se replie en s'animant ; réarranger la maquette en parcours d'utilisateur | Codé (bande `m-thin-in` / `m-thin-out`) ; parcours : à faire |
| 15/12/2026 14:34 | « commence le dev du mobile » ; construction : « GPUI sur mobile » ; maquettes : « Je les valides, n'oublie pas les retours que je t'ai fais dessus aujourd'hui » | D-282, § 6 |
| 15/12/2026 16:55 | « met en pause la construction du tel stp » | En pause après l'essai sur l'émulateur (`90658de`) ; émulateur éteint ; reprise à la demande |
| 15/12/2026 19:55 | « en attendant continue le téléphone » (pendant le build 0.4.9) | Contacts (78c), More › Swipe actions (78n), Calendar (78c, 78j), § 6 |
| 16/12/2026 00:59 | « ajoute tout pour le téléphone » | Tout ce qui reste des maquettes 78, par lots (§ 6) |
| 15/12/2026 22:35 | « Tu peux continuer je valide, et fais la syncro » (My tasks en haut à droite et formulaire de tâche validés) ; 23:56 : « Ok on fera la 0.5 plus tard, avance sur le tel » | Place d'abord (D-285), puis organisation, puis code scanné |

## 2. Validé par l'utilisateur

- **Balayages (78g)** : actions rapides au balayage d'une ligne, à personnaliser dans les
  réglages (78n, § 3.4).
- **Pas de puces (« bulles ») pour les filtres**, ni ligne de résumé en haut : refusé le 13/12
  21:22.
- **Place et filtres sous la barre d'onglets**, dans la bande du bas, en boutons fins (13/12
  21:31) ; la bande se replie, animée, là où ils n'ont pas lieu d'être (15/12 12:52).
- **Maquettes 78 validées** (15/12 14:34).
- **Construction : GPUI sur mobile** (15/12 14:34, D-282) ; cœur Rust partagé.

## 3. Ce que montrent les maquettes (proposé, sauf § 2)

### 3.1 Structure
- Cinq onglets en bas : Vault, Contacts, Calendar, Library, More (Health, Activity, réglages
  du téléphone, organisations, Lock Cleis sous More).
- Thème sombre de la charte « Apps interne », accent bronze ; iOS montré, Android avec les
  mêmes écrans (geste retour, empreinte).
- Tablette : trois colonnes comme l'ordinateur (places, liste, élément) (78l).

### 3.2 Place et filtres : deux boutons fins sous les onglets (78f)
- Sous la rangée d'onglets, dans la bande du bas (celle de l'indicateur d'accueil), deux
  boutons fins (26 px) : à gauche **la place** (espace, plusieurs, un dossier ; pastille de
  couleur ou icône, chevron vers le haut), à droite **Filters** avec leur nombre (contour de
  l'accent quand des filtres sont actifs).
- Chaque bouton ouvre une **feuille qui monte du bas** (ressort), à mi-hauteur ou tirée en
  pleine hauteur, fermée par un glissement vers le bas.
- Feuille des places : raccourcis (All, Favorites, 2FA, To fix), puis chaque coffre et ses
  espaces cochés (un ou plusieurs), un espace déplie ses dossiers ; « Show N items » dit ce qui
  restera.
- Feuille des filtres : quoi montrer (plusieurs, chacun avec son nombre), le tri, grouper par
  espace ; Clear en haut à gauche.
- Le titre de l'écran dit ce qui est montré (« 3 of 6 items »).
- Rien trouvé : l'écran dit quel filtre vide la liste et le retire en un geste.
- Appui long sur le bouton de place : retour à All items.
- La même paire de boutons dans chaque onglet :
  - Contacts : My contacts, espaces d'une organisation · types, étiquettes.
  - Calendar : calendriers montrés · tâches, week-ends ; vue Team : équipe ou groupe · People.
  - Library : espaces ; dans une table, le bouton de gauche choisit la vue (Cards, Board,
    Calendar, vues de la table) · filtres de la table.
  - Health : places · problèmes.

### 3.3 Espaces (78e)
- La barre latérale de l'ordinateur devient la feuille des places (Mail, Fichiers) : une place
  montrée à la fois, « Select » pour en cocher plusieurs.
- Une section par organisation, repliable (gardé). Organisation verrouillée : dite sur place,
  son PIN dans une feuille (Face ID si sa politique le permet, D-98, D-231). Injoignable :
  « offline · depuis ».
- Un espace ouvert : nom, organisation, membres ; ses dossiers puis ses éléments ; la recherche
  cherche dans l'espace, tirée vers le bas partout.

### 3.4 Actions sur un élément (78g, 78n)
- Appui long : copier identifiant, mot de passe, code 2FA, ouvrir le site, favori, déplacer,
  partager avec un membre, corbeille.
- **Balayages** (validé) : deux actions de chaque côté par défaut ; un balayage complet fait la
  première. Toast « Password copied · cleared in 30 s ».
- **Réglages › Swipe actions** (78n) :
  - une ligne par onglet (Vault, Contacts, My tasks, Library) avec ses actions de chaque côté ;
  - par onglet : aperçu en direct, gauche / droite, jusqu'à trois actions par côté,
    réordonnées par leur poignée, Reset ;
  - choix d'une action dans une feuille (couleur propre ; une action déjà prise dit où ;
    « None » laisse le côté vide) ;
  - interrupteurs : balayage complet = première action ; vibration au seuil ;
  - un élément sans l'action (pas de 2FA) montre la suivante ;
  - gardé dans les préférences du coffre (D-225) : le même sur téléphone et tablette.
- Défauts : Vault ← copier le mot de passe, code 2FA · → favori ; Contacts ← appeler, message
  · → favori ; My tasks ← demain, une date · → fait ; Library ← favori · → corbeille (demande
  d'abord pour une page qui a des sous-pages).
- Édition complète (abonnement, colonnes de l'organisation, fichiers, « Add a field ») ;
  historique avec restauration.

### 3.5 Autres écrans
- 78a : ouverture Face ID / mot de passe ; un élément (copie en un geste, anneau du code 2FA,
  fuite dite sur l'élément) ; recherche partout (71f).
- 78b : remplissage par le système (iOS AutoFill credential provider, Android Autofill
  service ; pas de clavier à nous) ; nouvel élément, générateur, clé 2FA par QR ; widget des
  codes 2FA (favoris, masqués tant que le téléphone est verrouillé).
- 78c, 78j : Contacts (appel, message, mail, plan ; liés, 71d) ; Calendar (jour avec heures,
  semaine en liste, mois à points, Team, My tasks ; réponse Going / Maybe / No ; rappels en
  notifications).
- 78d, 78i : Library (lecture et écriture, barre au-dessus du clavier, « / » ou + en quatre
  groupes ; tables en cartes, une ligne = sa page) ; Health de 77 ; premier lancement (code
  scanné depuis l'ordinateur : clé propre au téléphone, D-193 ; ou coffre ouvert depuis sa
  place).
- 78h : notifications sans secret sur l'écran verrouillé ; approuver un ordinateur depuis le
  téléphone (même code sur les deux écrans, puis Face ID) ; admin sur téléphone (membres,
  espaces, activité, demandes ; politique, chiffrement, serveur, sauvegardes restent sur
  l'ordinateur) ; partage d'un élément.
- 78k : hors ligne (coffre scellé sur le téléphone, changements en attente) ; même champ changé
  des deux côtés = une question ; masqué dans le sélecteur d'apps, captures bloquées sur
  Android ; Security (ouverture, verrouillage, presse-papiers, « Forget this phone »).
- 78l : noms Cleis sur les appels sans copier les contacts (iOS Call Directory, identification
  de l'appelant Android) ; import depuis le carnet du téléphone.

## 4. À décider par l'utilisateur (78m)

1. ~~**Comment construire l'app.**~~ GPUI (D-282). Cœur Rust partagé dans les deux cas (`cleis-core`,
   `cleis-store`, `cleis-crypto`, `cleis-net`).
   - Écrans natifs (SwiftUI, Jetpack Compose) : contrôles des systèmes ; deux codes d'interface.
   - Écrans GPUI par gpui-mobile : un seul code avec l'ordinateur ; crate très jeune, iOS de
     GPUI encore une demande de fusion chez Zed (#43655).
2. **Notifications push** : passent par Apple et Google ; le serveur du NAS ne pousse pas seul,
   il faut un relais.
3. **Stores (dépense)** : Apple Developer 99 USD par an ; Google Play 25 USD une fois.

À confirmer : ce qui reste sur l'ordinateur ; Library (Word, PowerPoint, PDF en lecture seule
sur téléphone).

## 5. Pour le code (quand il sera demandé)

- Maquette validée avant chaque écran (règle du projet) ; les scénarios de ce document
  deviennent les essais de bout en bout.
- Préférences des balayages dans `Preferences` (synchronisées, D-225) ; actions nommées en
  anglais dans les données, jamais traduites dans un id.
- Les choix du téléphone qui ne concernent que lui (ouverture, verrouillage, presse-papiers)
  ne vont pas dans `Preferences` (réglages propres à l'appareil).
- iOS : extension AutoFill credential provider, extension Call Directory, widget ; Android :
  Autofill service, identification de l'appelant, `FLAG_SECURE` sur les écrans de secrets.

## 6. Code (D-282)

- Crate `crates/cleis-mobile` : `app.rs` (écrans), `theme.rs` (jetons, `apply` pour
  gpui-component), `assets.rs` (icônes et Geist de `cleis-app`), `demo.rs` (coffre fictif),
  `ios.rs` (`cleis_ios_main`), `main.rs` (fenêtre d'ordinateur 390×844 : `--vault`,
  `--unlocked`, `--open <nom>`, `--sheet place|filters`, `--tab more`).
- Essais : `cargo test -p cleis-mobile` (déverrouillage, recherche et filtres, élément copié,
  feuille Place et verrouillage). Captures : `design/tools/mobileshots.sh` →
  `target/mobile-captures/`.
- Fait : déverrouillage, Vault, élément, feuilles Place et Filters, More › Lock Cleis ;
  balayages du Vault (78g, défauts de 78n : ← Password, Code · → Favorite ; repos sur les
  actions passé la moitié, balayage complet à 60 % de la largeur ; un appui ferme une ligne
  ouverte ; `Session::swipe`, `swipe_actions`, ids `m-row-<id>`, `m-swipe-<action>-<id>` ;
  capture `--swipe <nom>:<décalage>`).
- Essayé le 15/12 sur l'émulateur du PC (Android 16, `medium_phone`, image Google Play
  x86_64) : déverrouillage au clavier virtuel, Vault, élément, copie du mot de passe (presse-papiers
  du système, marqué sensible), barres du système respectées. Pas encore sur un vrai téléphone.
  Ajouts à la plateforme pour cela : texte tapé vers la boîte de GPUI, clavier virtuel montré
  et caché, zone sûre lue par JNI (`getRootWindowInsets`), presse-papiers par JNI.
- Essai : `android-build.ps1 -Sha <sha> -Release -Abis x86_64` (un APK de débogage plante
  dans le pilote Vulkan de l'émulateur : wgpu y allume `debug_utils`), émulateur lancé par la
  tâche planifiée « Cleis emulator » (fenêtre sur le bureau du PC), puis
  `C:\MATV_LOCAL\_Interne\Cleis\ci\android\try.ps1 -Apk <apk>` (installe, lance, tape le mot
  de passe de démo, captures `try1..4.png`).
- Reste sur Android : effacement du presse-papiers quand l'appli est en arrière-plan (Android
  10+ ne laisse plus relire).
- Contacts (78c, 15/12 soir) : `contacts.rs` ; liste par lettre (place et filtres dans les
  boutons fins : espaces de contacts, Favorites, With a phone, une étiquette), recherche par
  nom, société, e-mail ou numéro ; fiche avec Call, Message, Mail, Map (`contacts::link` :
  `tel:`, `sms:`, `mailto:`, `geo:0,0?q=` ; grisé et inerte sans numéro, e-mail ou adresse),
  numéros et e-mails copiés, adresse, anniversaire, éléments liés (ouverts dans le Vault).
  Android : `open_url` par un intent (`cleis-android/src/android/intent.rs` : `ACTION_DIAL`
  pour `tel:`, `ACTION_SENDTO` pour `sms:` / `mailto:`, `ACTION_VIEW` sinon).
- Swipe actions (78n, 15/12 soir) : `swipe.rs` (lignes du Vault et des Contacts, `RowId`,
  actions par onglet `catalog`, `row_actions` selon `Preferences::swipe`, synchronisé, groupe
  `swipe` de la fusion) et `settings.rs` (More › Swipe actions : un onglet par ligne, Full swipe
  et Vibrate ; un onglet : aperçu, Swipe left / right, trois actions au plus, ▲ pour monter,
  ✕ pour retirer, feuille de choix avec l'endroit où l'action sert déjà, Reset). Vibration :
  `performHapticFeedback` (`intent::haptic`). L'ordre se change par ▲ au lieu de la poignée
  de la maquette (glisser à faire). My tasks et Library : actions réglables, onglets pas encore
  faits.
- Essayé le 15/12 au soir sur l'émulateur : liste et fiche d'un contact, Call ouvre le
  composeur avec le numéro. Retour dans Cleis après une autre appli (corrigé dans
  `cleis-android`) : la fenêtre reste ouverte à `TerminateWindow` (surface seulement
  déconfigurée, `unconfigure_surface`), `InitWindow` suivant lui rend une surface
  (`replace_surface`, l'atlas des glyphes et des icônes est gardé) ; les fonctions de rappel
  (visibilité, taille, activité, apparence) partent hors du verrou de la fenêtre (verrou non
  réentrant : l'appli restait figée). Un glisser de côté (plus horizontal que vertical, au-delà
  de 8 px) arrive comme appui + mouvements, pour les balayages des lignes ; un glisser vertical
  reste un défilement.
- Calendar (78c, 78j, 15/12 soir) : `calendar.rs` ; Day (la semaine en haut, les événements
  du jour avec leur heure, puis ses tâches), Week (les jours en liste), Month (points de
  couleur par calendrier, le jour touché listé dessous), un seul choix en haut ; un balayage de
  côté sur la semaine ou le mois passe à la suivante ou la précédente (`CalUi::drag`,
  `cal_drag_end`). Calendriers : My calendar (sauf `no_local`) et ceux des comptes et liens
  utilisés (`OutsideCal::used`), cochés dans la feuille de la place (plusieurs) ; Filters :
  Tasks, Weekends (réglages du téléphone, pas ceux de l'ordinateur). Un événement : son
  calendrier, quand, rejoindre l'appel (`outside.join`), lieu ouvert dans les plans, personnes
  (contacts), rappel, répétition, notes. Une tâche : cochée d'un appui, sous-tâches cochées.
  My tasks (bouton en haut à droite du calendrier : la maquette ne dit pas où il s'ouvre ; à
  confirmer) : Today / Week / All, groupes Overdue, jours, No date ; balayages des tâches
  (78n : Done, Tomorrow ; « Move to a date » attend un sélecteur de date). Team attend les
  organisations sur le téléphone ; Going / Maybe / No : à faire.
- Formulaire (78c « New event », 15/12 soir) : `work_form.rs` ; + en haut du calendrier
  (événement) ou de My tasks (tâche), Edit sur un événement ou une tâche. Titre ; jour et
  heures (puces : feuille des heures et minutes, la fin suit le début) ou All day ; Calendar
  (My calendar et les calendriers des comptes où l'on peut écrire : un nouvel événement d'un
  compte part par l'ordinateur à sa prochaine synchronisation, `OutsideRef` sans id) ; People
  (contacts, recherche, Done) ; Reminder ; Repeat ; Notes. Tâche : Day (ou No date), Time,
  Duration. Delete en bas d'une modification (un événement qu'un compte connaît attend dans la
  corbeille que l'ordinateur l'efface là-bas, D-166). La feuille du mois sert aussi à
  « Move to a date » (balayage d'une tâche). Formulaire de tâche : pas de maquette à lui, même
  colonne que celui de l'événement.
- Essayé le 15/12 au soir sur l'émulateur (APK `8beb8f8`) : balayage complet d'un contact vers
  la gauche (Call, composeur ouvert), Calendar (Day, semaine suivante et retour par
  balayage, Month).
- Synchro (78d, 78k, D-285, 16/12) : `places.rs` ; premier lancement « Add this phone »
  (Open a vault from OneDrive / Google Drive, Try with a demo vault) : connexion dans le
  navigateur du téléphone (`cleis-places`, réponse sur 127.0.0.1), `vault.cleis` lu dans le
  dossier de Cleis du compte, puis le mot de passe ; tours de synchro au déverrouillage, toutes
  les 5 min et 20 s après un changement (`Session::dirty`) ; More › Sync ; bandeau « Not synced ·
  changes kept on this phone » (tap : Sync now). Essai `vault_opened_from_onedrive_and_synced`
  (faux OneDrive). APK : permission INTERNET ; secret Google pris par `android-build.ps1` comme
  les builds de l'ordinateur. Pas encore : dossier choisi par l'ordinateur (D-110), coffre sans
  mot de passe (D-96), conflit d'un même champ (78k « Changed twice »).
- Demande du 15/12 22:35 « fais la syncro », réponse de 23:56 : les trois chemins (place,
  organisation, code depuis l'ordinateur), la place d'abord ; le code scanné demande une
  version 0.5 de l'ordinateur, plus tard.
- Organisations (78e, 78h, D-286, 16/12) : `org.rs` ; adhésions lues dans le coffre, connexion
  au serveur avec les clés du coffre, envoi / réception / état toutes les minutes ou après un
  changement ; More liste chaque organisation (Synced, Not synced, Code needed…) et sa page
  (serveur, espaces, Sync now) ; code ou PIN dans une feuille (`Sheet::OrgAsk`). Espaces cachés
  (administrateurs, Billing, autre appli) hors des listes ; calendrier de l'organisation dans
  la feuille des calendriers. Essai `phone_syncs_with_the_organization` (tests/org.rs : un
  ordinateur et un vrai serveur Seamline).
- Vault complet (78a, 78b, 78g, 16/12) : `item.rs` (élément : favori, Edit, où il vit,
  code 2FA et son anneau rafraîchis chaque seconde, site ouvert, abonnement, colonnes du coffre,
  santé de l'élément ; appui long d'une demi-seconde = menu `Sheet::Hold`, le clic droit aussi ;
  Move to… ; corbeille ; History : anciens mots de passe et Restore, dates) ; `edit.rs`
  (modification et New item : Name, Username, Password et générateur dans une feuille, Website,
  Where, 2FA key, Subscription, colonnes du coffre et « Add a field », Notes ; valeurs lues par
  `cleis_core::edit`, refus dit sans rien écrire) ; recherche du Vault qui trouve aussi les
  contacts (78a). Pas de « Words » au générateur (l'ordinateur n'a pas de phrases de passe).
- Health (78d, 16/12) : `health.rs` ; quatre tuiles, la première non vide choisie d'office ;
  mot de passe partagé sur une ligne ; fuites demandées à Have I Been Pwned (préfixe SHA-1)
  quand l'ordinateur a allumé la vérification ; problèmes ignorés sur l'ordinateur ignorés ici.
- More (78d, 78k, 16/12) : groupes Health · Security, Sync, Appearance, Swipe actions ·
  organisations · Lock Cleis ; toucher l'onglet montré ramène à son premier écran. Réglages
  propres au téléphone dans `<coffre>.phone.json` (`phone.rs`, jamais dans `Preferences`) :
  verrouillage après 0, 1, 5, 15 min en arrière-plan ou jamais (`observe_window_activation`),
  presse-papiers vidé après 30 s, 1, 2 min ou jamais, masqué du sélecteur d'applis et des
  captures (Android : `FLAG_SECURE` par `AndroidApp::set_window_flags`, un seul interrupteur
  car le même drapeau fait les deux), thème Dark / Light / As the phone (`Tokens::light`),
  Forget this phone (coffre et fichiers voisins effacés, premier lancement). « Open with » reste
  le mot de passe : l'empreinte demande du code Java (BiometricPrompt), comme le remplissage
  par le système, le widget et les noms sur les appels (lot natif).
- Langue (78d, 16/12) : `i18n.rs` ; English ou Français (More › Language, `PhoneSettings::lang`,
  anglais par défaut). Traductions lues dans `cleis-app/i18n/fr.json` (communes) puis
  `cleis-mobile/i18n/fr.json` (mots du téléphone seul) ; `tr` / `trf!` pour un texte du code,
  `tr_owned` pour un texte connu au rendu (les composants de `ui.rs`, `field_row`, `sheet_line`,
  `say` traduisent eux-mêmes leur libellé), `i18n::{month, weekday, plural, space}` pour les
  dates, les pluriels et « My vault ». Langue par fil (`thread_local`) : chaque essai a la
  sienne. L'essai `every_marked_text_is_translated` échoue si un `tr("…")` n'a pas de français.
  Captures : `--lang fr`.
- Team et réponses (78j, 16/12) : `team.rs` ; Team dans le choix Day / Week / Month dès qu'une
  organisation a des membres (gardés de son dernier état, `OrgLink::members`) ; cinq jours
  ouvrés, une ligne par personne, case remplie selon la charge (tâches et calendrier publié,
  comme la vue Team de l'ordinateur, 7 h par jour) ; place : l'équipe ou un groupe, Filters :
  les personnes ; un jour touché liste ses éléments. Invitation (`Event::invite`, membre invité,
  pas l'auteur) : Going / Maybe / No, enregistrement `reply` envoyé à la synchro suivante.
- Library (78d, 78i, 16/12) : `library.rs` ; pages lues dans le coffre (documents Loro de
  l'ordinateur), copies mises de côté par une synchro fusionnées (`take_merges`, au chargement
  et après chaque synchro) ; arbre : Favorites (`prefs.library.favorites`), espaces des
  organisations, Private ; dossier, table (Cards, Board par son statut, ou une de ses vues :
  filtres et tri ; Filters : options du statut), ligne ouverte comme sa page (champs, texte,
  tâches du calendrier liées) ; page : blocs dessinés (titres, listes, cases, repli, citation,
  encadré, code, séparateur, lien, fichier, tableau simple, onglets et colonnes en suite,
  bloc synchronisé, signet) ; un bloc touché passe dans une boîte (styles gardés par
  `inline::Rich`), Entrée en fait un suivant, barre au-dessus du clavier (+, gras, liste, case,
  titre, supprimer, fini), « + » en trois groupes (Basic, Tables, Links ; Media attend le
  sélecteur de photos d'Android) ; nouvelle page, nouvelle ligne, titre écrit sur place ;
  balayages (favori, corbeille demandée pour une page qui en contient) et appui long. La
  recherche du Vault trouve aussi les pages. Pas sur le téléphone : vues Calendar / Timeline
  d'une table, fichiers ouverts (lecteur), commentaires, historique des versions.
- Synchro et organisation (78k, 78h, 78d, D-287, D-288, 16/12) : `conflict.rs` (champ par
  champ, « Changed on two devices »), `join.rs` (Join an organization, dossier choisi D-110,
  coffre sans mot de passe D-96 ; recovery key à l'ouverture), `admin.rs` (Members, Spaces,
  Activity, Requests, partage d'un élément) ; `MobileApp::org_call` pour une requête signée.
- Android et tablette (16/12) : écran gardé au-dessus du clavier (`jni_entry::keyboard_height`,
  `WindowInsets.Type.ime()`, relu chaque seconde) ; retour d'Android (arrive comme escape) :
  feuille, puis écran ouvert, puis Vault (`MobileApp::go_back`, `capture_key_down` sur la
  racine qui garde le focus) ; icône de l'appli (`packaging/android/res`, tirée de l'icône
  Windows, compilée par `aapt2 compile`) ; tablette dès 700 px de large : places, liste,
  élément côte à côte pour le Vault et les Contacts (78l).
- À faire : code scanné depuis l'ordinateur (version 0.5), Join an organization par une
  invitation (coffre neuf), Library ;
  APK essayé sur un vrai téléphone (`tools/local/android-build.ps1 -Sha <sha>` sur le PC,
  puis `adb install -r`) ; plateforme Android dans `crates/cleis-android` (D-282) ; un premier
  lancement fait le coffre de démo tant que le téléphone ne sait pas prendre un coffre ; iOS
  quand Xcode sera sur l'iMac (`setup-ios.sh --check`).
- Lot natif Android (D-295, 17/12) : Java dans l'APK ; empreinte (Open with › Fingerprint,
  keystore), secret du PIN dans le keystore, remplissage du système (`CleisAutofill`,
  `FillActivity`), widget 2FA (noms, code après l'empreinte), rappels en notifications, noms
  Cleis sur les appels (notification, rôle « Caller ID & spam »), clé 2FA par la caméra,
  « + » › Media › Pictures, import du carnet du téléphone, empreinte avant Approve (78h).
  Les onglets My tasks et Library des actions de balayage existent (le paragraphe plus haut
  date d'avant). Reste : glisser pour l'ordre des actions, vrai téléphone, iOS.
