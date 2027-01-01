# Cleis — décisions

Gestionnaire de mots de passe interne, usage personnel et d'équipe. Décisions prises le 24/11/2026.

- **D-01 Développement interne** (assouplie par D-27). Pas de produit du marché. Chiffrement par les fonctions de la plateforme
  (navigateur, OS, Node.js), aucune bibliothèque de chiffrement tierce. Services externes acceptés : SMS,
  notifications mobiles, connexion Google / Microsoft, e-mail.
- **D-02 Ergonomie d'abord.** La sécurité avancée est livrée par étapes ou derrière des réglages
  activables. Pas d'audit externe, outil non commercial.
- **D-03 Personnel et équipe.** Un coffre personnel par utilisateur et des espaces partagés par
  organisation. Mode local sans serveur pour un usage personnel ou sans hébergeur.
- **D-04 Deux modes de chiffrement par espace.** Simple (le serveur détient les clés, l'admin restaure)
  par défaut ; bout en bout au choix. Rechiffrement d'un espace d'un mode à l'autre, par l'admin, avec
  sauvegarde préalable. Copie de secours de la clé activable.
- **D-05 Plateformes.** Windows et macOS, en Rust, interface « nulle ou très limitée » (à préciser, voir
  En suspens).
- **D-06 Hébergement** (remplacée par D-20). OVH hébergement web Pro + e-mail OVH. L'offre Pro n'a pas de Node.js : le
  serveur sera en PHP, ou il faudra une offre Cloud Web ou un VPS (en suspens).
- **D-07 Cloudflare** (caduque avec D-26 : serveur joint par VPN, non exposé). Sous-domaine du serveur en DNS seul (sans proxy) : en mode simple, le proxy
  Cloudflare déchiffrerait le trafic et verrait les mots de passe. Le reste du domaine garde le proxy.
  Choix délégué par l'utilisateur.
- **D-08 Vérification en deux étapes.** À l'ouverture de l'application : facultative, activée et
  choisie par l'utilisateur (application, e-mail, SMS, clé). Connexion au serveur : politique de l'admin
  (obligatoire ou non, méthodes autorisées, mémorisation de l'appareil).
- **D-09 Extension de navigateur facultative.** Sans elle : copier-coller ou saisie manuelle. Mode
  d'installation en suspens.
- **D-10 Codes 2FA des comptes partagés** stockés dans le coffre (type de colonne « Code 2FA »).
- **D-11 Colonnes personnalisables.** Ajouter, masquer, réordonner ; types : texte, texte secret,
  nombre, prix, date, liste de choix, code 2FA, calcul, adresse web. Coût annuel calculé.
- **D-12 Sauvegardes chiffrées.** *(Fait par D-65.)* Dépôt GitHub privé ou SFTP. FTP non chiffré exclu. Clé de sauvegarde
  à conserver hors de l'application. Vérification par restauration d'essai.
- **D-13 Import CSV** (sortie de Notion) avec correspondance de colonnes ; export chiffré.
- **D-14 Outils admin.** Journal d'audit, rapport de santé ; historique des versions de chaque élément.
- **D-15 Réglages par défaut.** Effacement du presse-papiers : choix de l'utilisateur. Verrouillage après
  inactivité et biométrie : désactivés, l'admin décide. Générateur de mots de passe discret, jamais imposé.
- **D-16 Hors périmètre.** Partage temporaire avec une personne extérieure ; stagiaire sans accès au mot
  de passe (secondaire : le rôle « Stagiaire » existe, mais la protection n'est pas réelle).
- **D-17 Maquettes avant code**, selon la charte de design du projet (`claude/charte-design-apps.md`).

- **D-18 Langue.** Maquettes et développement en anglais ; versions publiées en anglais et en français
  (fichiers de traduction). Thème sombre / clair / système dans Settings › Preferences (24/11/2026).
- **D-19 Export de l'organisation** *(Appliqué à l'export vCard des contacts partagés, journalisé ; aucun export des éléments d'organisation n'existe : l'export chiffré ne prend que le coffre personnel.)* autorisé personne par personne par l'admin (colonne « Export » de
  Members) ; les administrateurs peuvent toujours exporter ; chaque export est inscrit au journal.
- **D-20 Stockage au choix, même interface.** Ce poste seul ; serveur de l'organisation (adresse saisie au
  premier lancement, ici le serveur de l'entreprise) ; stockage partagé sans serveur (dossier réseau,
  SFTP, dépôt GitHub privé). Sans serveur : bout en bout uniquement, ni rôles ni journal garantis.
- **D-21 Chiffrement toujours sur le poste** (proposé, à valider) : chaque élément chiffré par la clé de
  son espace ; la clé d'espace est remise chiffrée à chaque membre ; en mode Standard le serveur en garde
  en plus une copie de secours (restauration par l'admin). Le lieu de stockage ne voit que des données
  chiffrées ; HTTPS par-dessus. Conséquence sur D-07 à revoir : le proxy Cloudflare ne verrait plus que des
  données chiffrées.
- **D-22 Application Rust complète** (Windows, macOS). Chiffrement par les API du système : Windows CNG ;
  macOS CryptoKit (Swift seulement pour AES-GCM, petit module Swift d'Apple à intégrer). Interface : choix
  en suspens (fenêtres natives ou vue web du système).
- **D-23 Extension.** Le registre « ExtensionInstallAllowlist » ne force pas l'installation d'une extension
  hors store. Voies retenues à confirmer : Firefox par policies.json (extension signée par Mozilla) ;
  Chrome / Edge / Brave en mode développeur, chargée une fois par poste, guidée par l'app ; Brave peut aussi
  être lancé avec --load-extension.
- **D-24 Codes 2FA.** Codes d'application d'authentification (TOTP) calculés par l'app à partir du secret
  du QR code. Codes reçus par e-mail ou SMS : non calculables ; lecture d'une boîte e-mail en option
  future.

- **D-25 Premier lancement à deux choix** : « This computer only » (coffre personnel) et « Add an
  organization server » ; un seul champ accepte une adresse de serveur, de dossier réseau, SFTP ou GitHub,
  le type est détecté (24/11/2026, demande de l'utilisateur).
- **D-26 Serveur Sésame sur le serveur de l'entreprise** *(Mode dossier partagé sans serveur : non fait, sans demande ; le serveur universel D-63 couvre le besoin.)*, joint par le VPN existant. Le mode dossier
  partagé reste pour l'usage sans serveur, avec ses limites : droits de lecture par espace assurés par le
  chiffrement ; droits d'écriture, journal fiable et révocation non garantis.
- **D-27 Bibliothèques reconnues autorisées** (demande du 24/11/2026) : aucune primitive de chiffrement
  écrite à la main ; bibliothèques auditées (RustCrypto, curve25519-dalek, rustls), copiées dans le dépôt
  si utile, avec leurs mentions de licence conservées (MIT / Apache-2.0 l'exigent).
- **D-28 Interface à rendu natif** (sans vue web). Moteur : GPUI (D-33).
- **D-29 Safari** : extension emballée dans une app macOS ; diffusion hors App Store par signature
  Developer ID + notarisation (Apple Developer Program, 99 USD / an : dépense à valider).

- **D-30 Journal écrit par l'app** *(Journal tenu par le serveur depuis D-59 ; le journal par appareil n'est pas fait.)*, interrupteur dans *Security policy* (Record activity, Detail : Admin
  actions / Changes / Everything, Keep, Integrity + « Verify now ») — demande du 24/11/2026.
  Avec serveur : le serveur écrit le journal. En dossier partagé : chaque appareil écrit son propre fichier
  (pas de conflit d'écriture), ajout seul ; chaque événement est signé (Ed25519, clé de l'appareil) et lié
  au précédent (SHA-256) ; chaque appareil recopie dans son journal les têtes des journaux des autres
  (témoins), ce qui rend visibles une troncature ou une suppression. Le détail est chiffré pour les admins.
  Limites : falsification détectée, pas empêchée ; une lecture du fichier hors de l'app n'est pas journalisée.
- **D-31 Remplissage sans extension** (proposé) : *Quick Access* au raccourci global (Ctrl+Shift+Space)
  pré-filtré par le contexte, et « Fill best match » (Ctrl+Alt+A). Méthode « Automatic » : écriture dans le
  champ par l'interface d'accessibilité du système, frappe de touches sinon ; « Type » et « Paste » au choix.
  Contexte : programme au premier plan (.exe / bundle id), titre de fenêtre, adresse de l'onglet lue par
  accessibilité (interrupteur, coût de performance dans Chrome/Edge). Applis liées apprises au premier
  remplissage. macOS : permission Accessibilité. Plus tard : fournisseur d'identifiants macOS (signature à
  vérifier) ; plugin passkeys Windows 11 (passkeys seulement). Écrans 16, 17, 19.
- **D-32 Serveur à notre échelle** *(En partie remplacé par D-63 : écoute sur toutes les interfaces par défaut, réglable ; dossier restreint au service, Windows compris depuis l'audit S-7.)* (proposé) : un binaire Rust unique, service système sur le serveur de
  l'entreprise, écoute sur l'interface VPN seulement, TLS avec empreinte épinglée par le code d'invitation,
  SQLite (WAL) dans un dossier lisible par le seul compte du service ; le serveur ne voit que du chiffré et
  applique droits d'écriture, suppression, révocation, journal, versions, sauvegardes. Le « dossier chiffré
  verrouillé par l'app » demandé revient à ce service. Mode dossier conservé : chaque écriture est signée par
  son auteur ; une écriture d'un non-autorisé est ignorée et signalée (la suppression d'un fichier reste
  possible, détectée et réparable par sauvegarde).
- **D-33 Interface : GPUI** (décision de l'utilisateur, 24/11/2026). Proposé : gpui-component / gpui-kit
  (Longbridge, Apache-2.0) avec la révision GPUI qu'ils fixent, copiée dans le dépôt avec attribution ; une
  seule distribution GPUI dans tout le projet. Accessibilité par AccessKit (intégrée à GPUI). Icône de zone
  de notification et raccourcis globaux : tray-icon et global-hotkey (tauri-apps, MIT / Apache-2.0).
- **D-34 Safari, plan d'essai** : 1) app signée ad hoc par extension.js (sans adhésion) ; 2) non signée.
  La doc d'extension.js indique que les deux exigent « Allow unsigned extensions », que Safari désactive à
  chaque fermeture ; essai à faire sur un Mac (Xcode complet, Node 22.12+). 3) Developer ID (99 USD / an,
  dépense à valider) si le réarmement à chaque lancement est jugé inacceptable.
- **D-35 Nom proposé : Cléis** (affichage), « cleis » pour les identifiants (paquet, bundle id, dossier).
  En attente de confirmation ; recherche de marque INPI / EUIPO à faire avant toute diffusion externe.
- **D-36 « Browser extension » fusionné dans « Autofill »** (Paramètres › My account) : raccourcis,
  méthode, détection, applis liées, extensions par navigateur, permissions.
- **D-37 Nom : Cleis** (sans accent, confirmé le 24/11/2026) ; remplace D-35. Identifiants : « cleis ».
- **D-38 Réglages** (24/11/2026) : raccourcis globaux et remplissage activables un par un (interrupteurs
  dans *Autofill*, plus un interrupteur général) ; usage personnel sans journal (le journal n'existe que
  pour une organisation) ; extension web mise en pause (sections grisées).
- **D-39 Onglet Contacts** (demande du 24/11/2026), activable dans *Preferences › Tabs*. Même système de
  colonnes que le coffre (ajout, suppression, colonnes personnalisées), dossiers personnels et
  d'organisation, étiquettes, favoris, anniversaires, champs multiples typés (Work, Mobile…), éléments du
  coffre liés à un contact, *Merge & fix* (doublons par e-mail, téléphone, nom proche), import / export
  vCard 4.0 (RFC 6350) et CSV. Chiffré comme les mots de passe. Écrans 20 et 21.
- **D-40 Onglets masquables** dans *Preferences › Tabs* : Contacts, Health, Activity (24/11/2026).
  Masquer Activity ne coupe pas l'enregistrement du journal (réglé dans *Security policy*).
- **D-41 Dépôt et auteur** (24/11/2026) : dépôt privé `matv-studio/cleis`. Les commits sont signés
  « Claude <noreply@anthropic.com> » ; aucun nom ni adresse de compte personnel n'apparaît dans l'historique
  (demande de l'utilisateur, remplace la règle générale du projet pour cette app).
- **D-42 Architecture du code** : espace de travail Rust en crates — `cleis-crypto` (formats et
  combinaisons, aucune primitive maison), `cleis-core` (modèle sans E/S : coffre, contacts, colonnes,
  formules, TOTP, imports CSV/vCard, santé, doublons, journal, réglages), `cleis-store` (fichier SQLite où
  tout le sensible est scellé), puis `cleis-app` (GPUI) et `cleis-server`. Vecteurs de test officiels
  (NIST, RFC 9106, 7748, 8032, 6238, 4226) dans les tests unitaires.
- **D-43 CI** : formatage, lint et tests sur Linux et Windows à chaque envoi ; macOS lancé à la demande
  (les minutes macOS comptent 10 fois dans le quota GitHub des dépôts privés : à valider avant de
  l'automatiser).
- **D-44 GPUI par gpui-kit 0.11.0, version figée** (24/11/2026) : la dépendance unique `gpui-kit = "=0.11.0"`
  apporte l'instantané GPUI `gpui-pre 0.3.14` (avec AccessKit) et gpui-component ; `Cargo.lock` fige tout
  l'arbre. La copie du code dans le dépôt (D-33) n'est plus nécessaire tant que crates.io le fournit ; elle
  reste possible si une version disparaît ou casse. Composants de la charte refaits en primitives GPUI
  (`ui.rs`) ; seuls les champs de saisie viennent de gpui-component, recolorés par les jetons.
- **D-45 Création du mot de passe maître** au premier lancement : étape ajoutée sous les deux choix de
  l'écran 03 (deux champs, 10 caractères minimum). Pas de maquette dédiée : à valider sur capture.
- **D-46 Essais de bout en bout** dans `crates/cleis-app/tests/e2e.rs` avec le banc d'essai de gpui-kit
  (fenêtre sans écran, vrais clics et frappes) ; les éléments visés portent `.test_support()`.
- **D-47 Icône des préférences** (25/11/2026) : l'ancienne icône ressemblait à un soleil ; remplacée par le
  rouage de Lucide (ISC, attribution dans `icons.js` et `THIRD_PARTY.md`), ramené à la grille 16 px.
- **D-48 Apparence par défaut** *(Accent remplacé par D-51 ; le reste tient. D-51 prime sur la charte « aucun accent par défaut » pour Cleis : règle propre à l'app, audit U-13.)* (25/11/2026) : thème sombre, accent `#a57118` (« Bronze », encre noire : meilleur contraste, 5,0:1 ; remplace `#84580b`, changement du
  25/11/2026),
  étendue « Étendue » (onglets, choix, lignes actives en plus de l'action principale, des interrupteurs, de
  la sélection, du focus et du contour du plateau). Réglables dans *Preferences*.
- **D-49 Maquettes Contacts validées** (écrans 20, 21), 25/11/2026.
- **D-50 Connexion GitHub / Microsoft / Google et nouvel appareil** *(Code de configuration jamais fait ; GitHub par jeton (D-65), OneDrive / Google Drive par leur appli de bureau ; OAuth en suspens 4.)* (proposé, 25/11/2026, écrans 03, 22, 23).
  L'identification (qui je suis, où est mon coffre) reste séparée du déchiffrement (mot de passe maître),
  comme chez Bitwarden et 1Password. Se connecter à GitHub, Microsoft ou Google donne accès à
  l'emplacement du coffre chiffré (dépôt privé, dossier d'application OneDrive `Files.ReadWrite.AppFolder`,
  dossier d'application Google Drive `drive.appdata`, non sensible) ; le mot de passe maître reste demandé.
  Sans ces comptes : SFTP saisi à la main, ou « code de configuration » (QR + texte : emplacement et accès)
  affiché par un autre appareil ou imprimé dans un kit d'urgence. La sauvegarde devient une
  synchronisation (fusion par enregistrement, numéros de révision déjà présents dans le fichier).
  Suspens : enregistrement des applications OAuth (GitHub, Microsoft Entra, Google Cloud) au nom de
  l'entreprise ; ouverture sans mot de passe (appareil de confiance) reportée au serveur d'organisation.

- **D-51 Accent « Ochre »** (25/11/2026, remplace l'accent de D-48 ; le reste de D-48 tient) : piste C choisie
  par l'utilisateur, ocre du dossier classique `#e0a93b` (encre noire). Les teintes pâles tombent sous
  3:1 sur le thème clair (WCAG 1.4.11 : focus, états actifs) ; l'appli ajuste donc la luminosité de tout
  accent pour garder 3,6:1 sur la page (`fit_contrast`) : `#e0a93b` reste tel quel en sombre et devient
  ≈ `#a17419` en clair. Pastille « Amber » remplacée par « Teal » (trop proche de l'ocre).
- **D-52 Code `unsafe`** (25/11/2026) : `unsafe_code = "deny"` dans l'espace de travail (au lieu de
  `forbid`), et `#![forbid(unsafe_code)]` à la racine de chaque crate sauf `cleis-autofill`, dont seuls les
  modules `platform/windows.rs` et `platform/macos.rs` l'autorisent (appels Win32 et AppKit, chacun
  commenté). Le reste passe par des bibliothèques : `global-hotkey`, `enigo`, `arboard`, `uiautomation`.
- **D-53 Remplissage, règles retenues** (25/11/2026, applique D-31 ; écrans 16, 17) :
  - Ordre des propositions : appli liée, puis site enregistré (adresse de l'onglet), puis nom dans le titre.
    Dans un navigateur dont l'adresse est connue, le titre seul ne compte pas (une page peut afficher
    n'importe quelle marque). « Fill best match » ne remplit seul qu'un unique lien ou site ; sinon
    Quick Access s'ouvre (et toujours pour un simple nom si « Ask before filling » est actif).
  - Séquence : identifiant, Tab, mot de passe, Entrée si demandé. Si le champ suivant n'est pas un mot de
    passe (connexion en deux pages), Cleis s'arrête : la suite (mot de passe, puis code 2FA) attend le
    prochain « Fill best match » sur la même fenêtre, 2 minutes au plus. Focus déjà dans le mot de passe :
    l'identifiant n'est écrit que si le champ précédent est vide.
  - Avant chaque étape, la fenêtre au premier plan doit être celle demandée, sinon arrêt : un secret n'est
    jamais tapé ailleurs. Raccourcis relâchés avant de taper (Windows).
  - « Automatic » : écriture par UI Automation seulement dans les champs natifs (Win32, WinForms, WPF,
    XAML) ; pages web et contrôles maison : frappe (un changement de valeur par UIA n'y est pas toujours
    vu par la page). « Paste » vide le presse-papiers après 0,4 s.
  - Liens appris : le premier élément choisi dans Quick Access pour une appli (hors navigateurs) ; un
    second choix ne crée pas de lien. Retrait dans *Settings › Autofill › Linked apps*.
  - Raccourcis réglables (bouton « Change », enregistrement de la combinaison ; une touche seule ou
    Shift seul refusés) ; un raccourci pris par une autre appli est signalé « Unavailable ».
  - Limites de cette version : macOS sans lecture du champ ni de l'adresse (auto-type classique, non
    essayé faute de Mac) ; pas d'icône de zone de notification : Cleis doit rester ouvert ; Linux sans
    détection (développement seulement).
- **D-54 Colonnes et import** (25/11/2026, écrans 02 et 14) :
  - Menu *Columns* : clic = afficher / masquer, glisser = réordonner (déposer sur une colonne de l'autre
    groupe l'affiche ou la masque aussi), corbeille au survol pour une colonne personnalisée. Les valeurs
    des colonnes personnalisées se saisissent dans l'inspecteur, lues selon le type (date, nombre, prix,
    liste…) ; une valeur refusée garde le champ en rouge et n'est pas écrite. Formules : calculées, non
    saisissables.
  - Import : étapes 1 (Fichier) et 3 (Vérification) ajoutées aux maquettes (14a, 14c). Une colonne Cleis
    ne reçoit qu'une colonne du fichier (la précédente passe à *Skip*). Un élément déjà présent (même
    espace, même nom et identifiant, sans tenir compte des accents ni de la casse) est ignoré par défaut.
  - Page *Import & export* sous *My account* tant que le serveur n'existe pas (dans les maquettes elle
    est dans le groupe de l'organisation). L'export chiffré reste grisé jusqu'à *Sync & backups*.
  - Quick Access sous Windows : plus d'appui simulé sur Alt (GPUI et la reprise de Cleis) ; il arrivait
    à l'appli au premier plan, qui affichait ses touches d'accès et gardait le clavier (essai Bloc-notes
    du 25/11/2026). Reprise par une touche F22 factice, comme Chromium.
- **D-55 Arrière-plan** (25/11/2026, remplace la limite « pas d'icône » de D-53) : icône dans la zone
  de notification (Windows) ou la barre des menus (macOS), menu natif *Open Cleis*, *Lock*, *Quit
  Cleis* ; un clic sur l'icône ouvre la fenêtre (Windows). Fermer la fenêtre la cache : les raccourcis
  restent actifs ; quitter se fait par le menu de l'icône. *Open at login* (activé par défaut, D-38)
  écrit `HKCU\…\Run` (Windows) ou un LaunchAgent (macOS) avec `--background` (icône seule au
  démarrage) ; rien n'est écrit pour le coffre de démonstration. Garde-fou du remplissage : aucune
  valeur n'est écrite si le focus n'est pas dans un champ de texte ; masque de la touche Alt (0xE8)
  quand un raccourci la contient.
- **D-56 Contacts** (25/11/2026, écrans 20, 21) : édition dans l'inspecteur comme pour le coffre
  (nom en une case : dernier mot = nom de famille ; poste et société sous le nom). Valeurs multiples :
  clic sur le type (Work, Mobile…) pour passer au suivant, « + » ajoute une ligne et y place le
  curseur, une ligne vidée est retirée. Adresse saisie sur une ligne (rue, code postal ville, pays) ;
  anniversaire `Mar 12`, `12/03`, `12 mars 1990`. Étiquettes : « + » (liste des existantes ou nouvelle),
  croix au survol. Onglets Details / Linked (éléments du coffre liés, copie du mot de passe) /
  History. Dossiers de l'organisation créés par « + ». *Merge & fix* : le premier groupe s'ouvre, le
  contact le plus complet est gardé (clic sur l'autre carte pour inverser) ; « Not a duplicate » est
  retenu dans les préférences du coffre. Import vCard depuis la barre latérale (dans le dossier
  affiché) ; *Share vCard* enregistre un fichier .vcf. Suppression après confirmation, définitive.
  Reste : menu *Columns* et filtres pour les contacts, import CSV de contacts.
- **D-57 Sécurité du compte** (25/11/2026, écrans 05, 06) : code de vérification à l'ouverture par
  appli d'authentification (clé de 160 bits, QR + clé à recopier, activation après un code juste,
  8 codes de secours à usage unique) ; e-mail, SMS et clé de sécurité attendent le serveur. Le code est
  vérifié une fois le coffre ouvert : il protège l'usage de Cleis sur cet ordinateur, pas le fichier
  copié (protégé par le mot de passe maître). Verrouillage après inactivité pour le coffre personnel
  (Never, 1, 5, 15, 30 min, 1 h ; résout « En suspens » 5). Effacement du presse-papiers réglable
  (10 s à 2 min). Changement du mot de passe maître : mot de passe actuel vérifié, 10 caractères au
  moins, mêmes réglages Argon2id. Biométrie : grisée (prévue).
- **D-58 Synchronisation par dossier** (25/11/2026, applique D-50 sans attendre l'enregistrement OAuth) :
  la place de synchronisation est un dossier ; OneDrive et Google Drive passent par leur appli de
  bureau (dossier synchronisé), un partage réseau, Dropbox ou une clé USB par « Folder ». GitHub et
  SFTP restent grisés. Fusion ligne par ligne sans déchiffrer : chaque enregistrement, espace et
  réglage garde la version modifiée en dernier (colonne `changed`, millisecondes, ajoutée par une
  migration) ; un élément effacé définitivement est retenu (`purged`) et ne revient pas ; un mot de
  passe maître changé ailleurs est repris (même clés de compte, scellées autrement). La copie fusionnée
  remplace celle du dossier en une fois (écriture à côté puis renommage). Synchronisation à
  l'ouverture, toutes les 5 minutes et au verrouillage. Réglages de la place propres à l'ordinateur
  (`<coffre>.sync.json`). Sauvegardes datées sur l'ordinateur (une par jour, « Back up now », 10 / 30
  / 100 versions), restauration par fusion. Export chiffré = copie du coffre (mot de passe maître).
  Kit d'urgence : PDF d'une page (emplacements, place pour écrire le mot de passe). « Restore my vault »
  au premier lancement (écran 22). Code de configuration : avec les comptes GitHub / Microsoft / Google.
  Contacts supprimés : effacés définitivement (remplace la suppression douce).

- **D-59 Serveur d'organisation** (25/11/2026, applique D-21, D-26, D-30, D-32 ; écrans 03, 05b, 07–11,
  13, 18, 24, 25) :
  - `cleis-server` : un binaire, un fichier SQLite (WAL, `secure_delete`), HTTPS par rustls avec un
    certificat Ed25519 auto-signé fait à `init` ; commandes `init`, `run --listen ADRESSE_VPN:PORT`,
    `invite`, `rotate --finish`, `status`. Il ne détient aucune clé qui ouvre un élément.
  - Confiance : le code d'invitation porte un jeton à usage unique (10 octets) et les 10 premiers
    octets du SHA-256 du certificat ; l'app n'accepte que ce serveur dès la première connexion puis
    garde l'empreinte entière. Code de 32 caractères (8 groupes) au lieu des 8 de la maquette :
    un code court exigerait un échange PAKE (SPAKE2, CPace) pour ne pas être devinable hors ligne ;
    à reconsidérer si la longueur gêne. Rotation : nouveau certificat annoncé par la connexion
    épinglée, mis en service au redémarrage 7 jours après (ou `rotate --finish`).
  - Connexion : signature Ed25519 de la clé du compte sur un défi du serveur lié au certificat ; code
    d'appli d'authentification si le membre en a un (rejeu refusé, appareil mémorisé N jours selon la
    politique) ; si la politique l'exige et qu'il n'en a pas, session limitée à sa mise en place.
    E-mail, SMS, comptes Google / Microsoft, clés de sécurité : grisés (service extérieur ou dépense).
  - Clés : chaque clé d'espace est enveloppée pour chaque membre ; un membre ajouté attend qu'une app
    qui tient la clé l'enveloppe pour lui (membre de l'espace, ou admin par la clé d'organisation).
    Clé d'organisation (X25519) faite par le premier admin, enveloppée pour chaque admin ; espaces
    Standard = copie enveloppée pour elle. Clé de secours facultative, hors ligne (fichier texte), pour
    tous les espaces ; « Use » redonne leurs espaces aux membres en attente.
  - Droits vérifiés par le serveur : Edit / Delete (lignes envoyées), Manage, Audit ; See est appliqué
    par l'app (le poste tient la clé). Rôles par défaut Admin, Member, Read only, Intern ; rôles créés
    par les admins. Le dernier admin ne peut être rétrogradé ni retiré.
  - Synchronisation : lignes scellées, la plus récente gagne (`changed`), versions gardées (20 par
    élément), suppressions définitives propagées ; espaces d'organisation hors des copies personnelles
    et des sauvegardes personnelles. Retrait d'un membre ou d'un espace : l'espace est marqué
    « Re-encrypt advised » ; le rechiffrement (nouvelle clé, tout rescellé, génération +1) se fait
    depuis Encryption, avec changement de mode Standard ↔ End-to-end.
  - Journal écrit et signé par le serveur, chaîné, rétention par ancre (le reste se vérifie) ; vues,
    copies, remplissages, exports signalés par l'app avec le nom de l'élément scellé pour la clé
    d'organisation (lisible des admins seuls). Export refusé par le serveur sans l'autorisation
    « Export ».
  - Sauvegardes de l'organisation : copie du fichier du serveur scellée avec une clé de sauvegarde
    (gardée dans le coffre de l'admin, téléchargeable), vérification, restauration (même organisation,
    même certificat ; sinon par la ligne de commande).
  - Politique appliquée par l'app : délai de verrouillage plafonné, accès hors ligne (espaces masqués
    au-delà), seuils du rapport de santé, méthodes de remplissage. Heures affichées à l'heure locale.
- **D-60 Super Admin, sans clé de sécurité** (25/11/2026, demande de l'utilisateur ; écrans 07, 07e,
  26–28) :
  - Rôle « Super Admin » donné au créateur de l'organisation. Il peut être transféré à un autre membre
    (menu ⋯ du membre › « Transfer Super Admin » : l'autre devient Super Admin, soi-même Admin) ou
    ajouté à un autre (« Make Super Admin ») ; il en reste toujours au moins un.
  - Ce qui lui est réservé (droit « Admins, roles, server keys ») : donner ou retirer les rôles Admin
    et Super Admin, inviter ou retirer un admin, modifier les rôles, clé de secours, rotation de la clé
    du serveur, restauration d'une sauvegarde. Admin garde tout le reste (membres, espaces, politique,
    chiffrement des espaces, journal, sauvegardes). Proposé, à ajuster à l'audit si besoin.
  - Les deux rôles tiennent la clé d'organisation et exportent toujours. Un serveur antérieur reçoit
    le rôle à l'ouverture (premier admin promu).
  - Clés de sécurité retirées partout (déverrouillage, code à l'ouverture, méthodes de la politique ;
    remplace la mention de D-08).
  - Pages ajoutées : Profile (nom, e-mail, empreinte de la clé du compte), Devices (appareils
    connectés ou mémorisés, déconnexion), Spaces (renommer, supprimer un espace et son contenu pour
    tous, avec confirmation).
  - Captures : thème sombre seulement désormais (`THEMES="dark light"` pour les deux).
- **D-61 Espaces réservés** (25/11/2026, demande de l'utilisateur : comptabilité ou direction hors
  de portée de l'administrateur technique) :
  - Case « Reserved » d'un espace (Spaces, dialogue New space), réservée au Super Admin. Un espace
    réservé est forcément End-to-end (sans copie pour la clé d'organisation) ; réserver un espace
    Standard ouvre d'abord son rechiffrement en End-to-end.
  - Le serveur refuse à tout autre qu'un Super Admin : changer ses membres (y compris s'y ajouter),
    l'inviter, le renommer, le supprimer, le rechiffrer, le libérer. Les admins qui n'en sont pas
    membres ne le voient pas (ni dans l'état, ni dans les listes de membres, ni dans le journal).
  - Chaque accès garde qui l'a donné ; une app ne remet la clé d'un espace réservé qu'à un accès
    donné par un Super Admin (défense en profondeur, si le serveur était trompé).
  - Clé Super Admin (X25519) faite par le premier Super Admin, enveloppée pour chacun, retirée à
    celui qui perd le rôle : le nom des éléments d'un espace réservé, au journal, est scellé pour elle
    (lisible des Super Admins seuls).
  - Corrige le trou relevé le 25/11 : un Admin pouvait s'ajouter à un espace End-to-end et recevoir
    sa clé de l'app d'un membre.
- **D-62 Dossiers personnels** (25/11/2026, demande de l'utilisateur) : un dossier est un espace
  du coffre personnel (sa propre clé). « + » du groupe Personal, « ⋯ » au survol : renommer,
  supprimer (My vault ne se supprime pas ; le contenu, corbeille comprise, revient dans My vault,
  rescellé avec sa clé). Déplacement d'un élément par le menu de l'inspecteur (« Move to … »).
  « All items » regroupe tous les dossiers. Un dossier supprimé est noté effacé : une
  synchronisation ne le ramène pas. Maquettes 01d, 01e.
- **D-63 Serveur universel, organisation créée depuis l'appli** (25/11/2026, demande de
  l'utilisateur : ne pas attendre un système ou un type de serveur, ne rien brider) :
  - `cleis-server` tourne partout : Linux (systemd), Windows (service SCM, `windows-service`),
    macOS (launchd), Docker (`deploy/`). `install` / `uninstall` posent le service ; `--print`
    affiche le fichier sans rien écrire. Dossier par défaut propre à chaque système
    (`CLEIS_DATA` sinon). Sous Linux, un dossier gardé dans un répertoire personnel garde son
    propriétaire (`User=` du service).
  - `cleis-server.toml` dans le dossier : adresses d'écoute (IPv4 et IPv6 par défaut), sauvegardes
    automatiques (toutes les 24 h, 30 gardées), et sections prêtes pour l'e-mail (SMTP), les SMS
    (passerelle HTTP) et la connexion Google / Microsoft (OpenID Connect). Commandes ajoutées :
    `invite`, `backup`, `restore`, `status`, `rotate --finish` ; `/v1/health` pour la supervision.
  - Settings › Organization › Create an organization (maquette 25b) : « This computer » lance le
    `cleis-server` livré à côté de Cleis, dans le dossier de données de l'utilisateur, sur le premier
    port libre à partir de 8443, et rejoint en premier admin (Super Admin) ; « Another machine »
    donne les commandes à copier. Le serveur tourne tant que Cleis tourne (la zone de notification
    le garde ouvert), s'arrête avec lui, redémarre à l'ouverture du coffre ; « Install » le pose en
    service système (droits administrateur demandés).
  - Page Server d'une organisation hébergée ici (maquette 24b) : état, adresses à donner aux
    membres (copie), Install.
  - Versions : `cleis-server` livré dans les archives Windows et macOS, archive Linux à part.

- **D-64 Deuxième étape de connexion par e-mail, SMS, Google, Microsoft** (25/11/2026, demande
  de l'utilisateur : implémenter ce qui dépend d'un service extérieur, prêt dès sa configuration) :
  - Le serveur dit ce qu'il sait faire (`[smtp]`, `[sms]`, `[[oidc]]` de `cleis-server.toml`) ;
    la politique de sécurité n'offre que ces méthodes (case grisée sinon, info-bulle : quelle section
    ajouter). Un membre en choisit une (Profile › Second step, ou à la demande de la politique).
  - E-mail (lettre, SMTP) et SMS (n'importe quelle passerelle HTTPS, gabarit `{to}` `{code}`
    `{text}`) : code à 6 chiffres gardé haché 10 min, 5 essais, un envoi par minute au plus.
  - Google / Microsoft : OpenID Connect, code d'autorisation avec PKCE et redirection locale
    (`http://127.0.0.1:<port>`, RFC 8252) ; le navigateur affiche la page du fournisseur. Le serveur
    vérifie le jeton d'identité (signature RS256 par les clés publiées, émetteur, audience,
    expiration, domaine), le lie au membre (émetteur + sujet) et ne l'accepte qu'une fois.
    RS256 passe par `cleis-crypto` (`ring`), essayé sur le vecteur de la RFC 7515 A.2.
  - Aucun compte ni enregistrement n'est fait par Cleis : l'organisation crée son client OAuth
    (Google « Desktop app », Microsoft Entra) et sa passerelle SMS ; guide dans `deploy/README.md`.

- **D-65 Places GitHub et SFTP** (25/11/2026, même demande) : remplace l'attente d'un
  enregistrement OAuth (D-50, D-58) pour ces deux places.
  - GitHub : un fichier d'un dépôt privé, par l'API « contents » et un jeton d'accès personnel
    (fine-grained, ce dépôt seulement, Contents en lecture-écriture) ; aucune appli à enregistrer.
    Adresse complète acceptée (GitHub Enterprise : API sous `/api/v3`). L'envoi donne le sha lu :
    si un autre appareil a envoyé entre-temps, relecture, fusion, nouvel envoi (3 essais).
  - SFTP : `russh` + `russh-sftp` (Rust pur, `ring`), mot de passe ou clé privée OpenSSH. Clé du
    serveur montrée à la première connexion (« Connect to trust »), vérifiée ensuite : une autre
    clé arrête la synchronisation. Écriture à côté puis renommage.
  - Le fichier est lu dans une copie locale (`<coffre>.remote`), fusionné comme une place dossier
    (lignes scellées), renvoyé s'il a changé. Le secret de la place est scellé dans le coffre.
  - Premier lancement : restauration depuis GitHub ou SFTP (mêmes dialogues). Sauvegardes de
    l'organisation : copie scellée de chaque sauvegarde dans un dossier GitHub ou SFTP.
  - Maquettes 23b, 23c. Essais : `sync_github_place` (faux GitHub local), `openssh_round_trip`
    (vrai serveur OpenSSH quand il est installé).

- **D-66 Déverrouillage par Windows Hello / Touch ID** *(Retiré par D-71.)* (25/11/2026, même demande) :
  - Sur cet appareil seulement (Settings › Security › Unlock with …) : une clé aléatoire scelle
    les secrets du compte dans `<coffre>.bio` ; le système la garde pour l'utilisateur (Windows :
    DPAPI ; macOS : trousseau de session) et Cleis ne la lit qu'après sa vérification (Windows :
    `UserConsentVerifier`, au-dessus de la fenêtre sous Windows 11 ; macOS : LocalAuthentication,
    Touch ID ou mot de passe du Mac). Linux : pas de méthode, l'option est grisée.
  - Le mot de passe maître reste la voie d'entrée (autres appareils, après désactivation) ; le
    changer ne casse pas la clé (mêmes secrets de compte).
  - Organisation : la politique « Biometrics » (désactivée par défaut) l'autorise ; désactivée,
    la clé de l'appareil est retirée à la synchronisation suivante.
  - Code système dans `cleis-autofill::biometric` (seul crate où `unsafe` est permis, D-52),
    vérifié par clippy pour Windows et macOS ; essai `biometric_unlock` avec une doublure
    (`test-support`). Reste à essayer sur un vrai Windows Hello et un vrai Touch ID.

- **D-67 Droits délégués à l'Admin** (25/11/2026, après l'audit complet) :
  - Quatre droits « délégables » : journal et rapport de santé (`Audit`), sauvegardes du serveur
    (`Backups`), clé de récupération et clés du serveur (`Keys`), règles de connexion et du journal
    (`Rules`). Seul un Super Admin les coche, et seulement dans la colonne Admin ; par défaut
    l'Admin n'a que le journal. Les autres rôles n'en reçoivent aucun.
  - Pourquoi : le Super Admin (comptabilité ou direction) décide ce qu'il confie ; la sauvegarde du
    serveur contient la clé du serveur et les clés des authentificateurs des membres.
  - Le serveur vérifie chaque droit (`backup`, `recovery`, `rotate`, `set_policy` si une règle
    change, `reset_step`) ; l'appli grise et verrouille les sections (« Set by a Super Admin »).
  - Corrige aussi S-1 (une invitation d'admin ne se renouvelle que par un Super Admin), L-1 (un
    changement refusé par le rôle est remis), L-2 (un élément de l'organisation n'en sort pas).
  - Maquettes 07f, 08b.

- **D-68 Menus contextuels, confirmations, Échap** (25/11/2026) :
  - Clic droit sur un élément du coffre, un espace ou un dossier de la barre latérale, un contact,
    un membre (maquettes 33 à 33d) : menu à la position du pointeur, sous-menus « ▸ » au survol,
    actions grisées avec leur raison en info-bulle (droits du rôle, règle L-2). Le menu « ⋯ » d'un
    membre et le clic droit partagent la même liste.
  - Raccourcis de l'élément choisi, quand aucune case n'a le clavier : Ctrl+C identifiant,
    Ctrl+Maj+C mot de passe, Ctrl+Alt+C code 2FA, Ctrl+D dupliquer, Suppr corbeille (⌘ sur Mac) ;
    Suppr sur un contact demande confirmation.
  - Confirmation (bouton rouge, Annuler a le focus ; Entrée et Échap annulent) avant : retirer un
    membre, transférer ou donner le rôle Super Admin, réinitialiser la vérification en deux
    étapes, déconnecter un membre partout, révoquer une invitation, quitter l'organisation,
    changer la clé du serveur, déconnecter la place de synchronisation (audit U-1, maquettes 34).
  - Échap ferme le menu ou le dialogue du dessus ; un clic hors d'un menu contextuel le ferme
    sans atteindre l'élément dessous (audit U-2).
  - Nouvelles routes du serveur : `/v1/members/reset-step` (droit Rules), `/v1/members/sign-out`
    (Manage) ; un admin visé demande le droit Admins.
  - Nom unique « Two-step verification » / « 2-step » pour la deuxième étape du serveur (U-4).

- **D-69 Onglets de coffre, plusieurs organisations par coffre** (25/11/2026, maquettes 32 à 32d) :
  - Preferences › Vaults : « Personal vault in its own tab » (désactivé par défaut : un seul onglet
    Vault, tous les coffres dans sa barre latérale) et le nom du coffre personnel (« My vault »,
    son premier espace renommé). Activé : le coffre personnel à gauche, puis un onglet au nom de
    chaque organisation, dans l'ordre d'adhésion ; chaque onglet a sa barre latérale (Folders,
    ou les espaces de l'organisation).
  - Un coffre peut appartenir à plusieurs organisations : réglage `orgs` (liste ; `org` garde la
    première pour les versions précédentes), un fichier local par organisation
    (`<coffre>.org-<id>.json`, l'ancien `.org.json` lu pour la première).
  - L'appli garde une organisation « montrée » (`Session::org`) et les autres à côté
    (`orgs_idle`) ; `in_org(clé, …)` met l'organisation voulue en place le temps d'une
    synchronisation, d'une réponse du serveur ou d'un rapport d'activité, puis remet la montrée.
    Pourquoi : les ~190 usages de `s.org` restent justes sans tout réécrire.
  - Droits, politique de remplissage, rapport de santé, verrouillage (le plus court), lecture des
    adresses (la plus stricte) : selon l'organisation de l'espace de l'élément. Un élément ne passe
    pas d'une organisation à une autre.
  - Réglages : un groupe par organisation ; « Add an organization » ouvre la page de jonction.
    Activity : l'organisation est le premier filtre quand plusieurs donnent le droit au journal.
  - Health : filtre de coffre en premier (tous, personnel, chaque organisation), puis les espaces
    de ce coffre (maquette 32e, demande du 25/11/2026 à 16 h).

- **D-70 Fin de l'audit complet** (25/11/2026, « pas de version tant que l'audit n'est pas fini ») :
  - Sécurité : plancher Argon2 (OWASP 19 Mio, 2 passes ; un coffre en dessous est relevé après
    déverrouillage), jeton GitHub en HTTPS seulement hors essais, jeton « appareil mémorisé » scellé
    dans le coffre, jetons d'identité récents (`iat`, `max_token_age` réglable, 600 s par défaut) et
    émis pour Cleis (`azp`), 10 codes e-mail / SMS par jour et par membre, actions GitHub épinglées
    par empreinte, restauration refusée si le journal de la copie ne se vérifie pas et membres
    retirés depuis gardés dehors, service Windows lancé depuis `Program Files` et dossier de
    données sans héritage, service Linux sous un compte `cleis-server` quand le dossier est à root.
  - Logique : adresse du serveur modifiable (clé épinglée inchangée), nom saisi à la création d'une
    organisation, groupes de contacts par organisation, invitations par e-mail quand `[smtp]` est
    réglé, Activity masquable, proposition de couper la biométrie après un nouveau mot de passe.
  - Interface : clic ailleurs ferme tout menu (le clic ne passe pas dessous, comme les menus
    système), Ctrl+N et flèches, noms unifiés, gris et voile de la charte, un seul dialogue de 420 px,
    explications en info-bulle (marque « i »), menus de 220 px.
  - Outils : licences dans les archives (`tools/licenses.py`), CI sur `feat/**` et `fix/**`, essais
    sautés interdits sur Linux (`CLEIS_REQUIRE_ALL`), `cargo audit` (échec sur vulnérabilité ; les
    crates non maintenues viennent presque toutes de GPUI, `chrono` aussi), `.dockerignore` et
    contrôle de santé qui joint le serveur, scripts de captures qui échouent quand une vue échoue.
  - Restent à décider (voir « En suspens » 10 à 14).

- **D-71 Choix de fin d'audit** *(S-9 remplacé par D-76 : Windows Hello revient, par une clé du TPM.)* (25/11/2026, réponses de l'utilisateur) :
  - S-9 : le déverrouillage par Windows Hello / Touch ID est retiré (appli, politique, module
    système, fonctions du coffre) : la clé gardée par DPAPI ou le trousseau restait lisible par
    tout programme de la session. Le fichier `<coffre>.bio` d'une version précédente est effacé à
    l'ouverture. Le mot de passe maître (et le code à l'ouverture) restent les seules entrées.
  - S-11 : les sauvegardes automatiques du serveur restent en clair, dans le dossier choisi dans
    `cleis-server.toml`, sans restriction ; le guide dit ce qu'elles contiennent.
  - L-9 : la branche GitHub est élaguée chaque semaine aux dernières versions (voir D-72).
  - U-9 : interface traduite en français (fichiers de traduction EN + FR, langue choisie dans
    Preferences) ; D-18 est remplacée sur ce point.
  - U-17 : les fonctions prévues mais non faites (fuites de mots de passe, extension de
    navigateur) sont retirées de l'interface et des maquettes jusqu'à leur arrivée.

- **D-72 Élagage de la branche GitHub** (25/11/2026, choix L-9) : une fois par semaine et par
  appareil, après une synchronisation réussie, Cleis réécrit la branche de la place GitHub avec
  ses 30 dernières versions (mêmes arbres et messages, sans parent plus ancien) et la remplace
  (`force`). Si un autre appareil a écrit pendant ce temps, rien n'est remplacé : nouvel essai la
  semaine suivante. L'historique plus ancien des autres fichiers de cette branche part aussi :
  une place GitHub vise un dépôt ou une branche qui lui est réservé. Code : `remote::prune`
  (essais `prune_keeps_the_last_versions`, `prune_steps_back_when_the_branch_moved`).

- **D-73 Traduction de l'interface** (25/11/2026, choix U-9) : le code garde l'anglais comme clé ;
  `crates/cleis-app/i18n/fr.json` donne le français (environ 950 entrées). `i18n::tr` (texte
  fixe), `trf!` (gabarit à `{}` ou `{N}`, l'ordre peut changer en français), `tr_owned` (texte
  venu d'une constante), `tr_dynamic` (message fait ailleurs : erreurs du cœur, du coffre, du
  serveur, avertissements d'import ; le gabarit qui colle le mieux gagne). Les composants
  (`chip`, `segmented`, `field`, `menu_item`, info-bulles, boutons de confirmation) traduisent
  eux-mêmes leur libellé. Pluriels : `élément{}` avec le même suffixe « s » qu'en anglais.
  - Langue : Preferences › Language region, gardée dans le coffre et dans `appearance.json` (écran
    de déverrouillage). Au premier lancement, la langue du système (`sys-locale`) ; un coffre
    neuf prend la langue affichée. Un changement s'applique tout de suite : les cases de
    l'inspecteur sont refaites, les placeholders des recherches changent.
  - Données non traduites : noms d'espaces et de colonnes choisis par l'utilisateur ; seuls les
    noms par défaut (« My vault », « My contacts », colonnes et rôles d'origine, types d'adresse
    Work / Mobile…) le sont, à l'affichage. Le journal d'activité garde les clés anglaises
    (`password`, `username`) : chaque membre les lit dans sa langue.
  - Montants : forme `€69.99` conservée en français (le format monétaire régional reste à faire,
    voir « En suspens » 15) ; la période (« / mois ») est traduite et relue par l'analyseur.
  - Essai : `tests/lang.rs` (binaire à part, la langue est un réglage du processus) ; vérification
    que chaque gabarit français garde les champs de l'anglais (`i18n::tests`). Captures :
    `UI_LANG=fr design/tools/appshots.sh`.
  - Le kit d'urgence (PDF) et la ligne de commande du serveur restent en anglais.

- **D-74 Mises à jour** (26/11/2026, demande de l'utilisateur, présentation reprise de Revel) :
  Cleis lit les versions publiées du dépôt public `matv-studio/Cleis` (API GitHub, sans jeton)
  au démarrage puis toutes les six heures. Une version plus récente fait paraître le bouton
  « Version x.y.z » en haut à droite ; Preferences › Updates donne la version installée, l'option
  « Recevoir les préversions » (par défaut : oui, toutes les 0.x en sont) et « Rechercher les
  mises à jour ». Les brouillons ne comptent jamais.
  - Installation (Windows) : par l'installateur, voir D-75 (remplace le remplacement des fichiers
    du zip portable, retiré avant toute version).
  - Ailleurs (macOS, Linux) : le bouton ouvre la page de la version.
  - Limite : la somme `.sha256` vient de la même version GitHub ; elle protège d'un
    téléchargement abîmé, pas d'un compte GitHub compromis. Signature des paquets (clé Ed25519
    dans les secrets du dépôt) : à décider, « En suspens » 16.
  - Jamais dans la démo, les captures ni les essais (`update.enabled` mis par `main.rs`).
    Captures : `--update 0.2.1 [--menu update]`.

- **D-75 Installateur Windows et une seule copie de Cleis** (26/11/2026, demande de l'utilisateur
  après un doublon de la version portable) : à partir de la 0.2.1, Windows reçoit
  `Cleis-x.y.z-<commit>-windows-x64-setup.exe` à la place du zip portable.
  - NSIS (`packaging/windows/cleis.nsi`) : licence zlib, sans dépense ; absent de l'image
    windows-2025 de GitHub, installé par Chocolatey au moment de la construction. Écarté : Inno Setup (absent de l'image windows-2025, licence commerciale
    demandée aux entreprises), MSI/WiX (installation par machine plus lourde, UAC).
  - Installation par utilisateur, sans administrateur : `%LOCALAPPDATA%\Programs\Cleis`, raccourcis
    menu Démarrer et bureau, entrée « Applications installées » (HKCU), désinstalleur qui garde
    le coffre et retire l'ouverture à la connexion. Anglais et français. Icône :
    `packaging/windows/cleis.ico` (tiré du logo, voir `design/logo/README.md` ; le 26/11/2026 :
    logos clair et sombre fournis, version claire pour l'exécutable, l'installateur et la zone de
    notification, la version du thème dans l'appli ; icône de l'exécutable posée par `build.rs`).
  - Une seule copie par utilisateur (`instance.rs`) : verrou `instance.lock` dans le dossier de
    données ; la copie qui le tient écoute sur un port local, noté avec un jeton aléatoire dans
    `instance.port`. Un second lancement fait revenir la fenêtre puis s'arrête (au démarrage de
    session : s'arrête seulement) ; `Cleis --quit` ferme la copie ouverte (le serveur qu'elle a
    lancé s'arrête avec elle). Le verrou part avec le processus : un plantage ne bloque rien.
    La démo et les captures n'y participent pas.
  - Mises à jour (D-74) : Cleis télécharge l'installateur et sa somme, le lance avec `/S /UPDATE` et
    se ferme ; l'installateur attend sa fermeture, installe, relance Cleis. Le remplacement des
    fichiers en place (zip portable) est retiré.

- **D-76 Ouverture de Cleis : mot de passe maître, Windows Hello ou rien ; clé de récupération**
  (26/11/2026, maquettes 35h à 35k validées) :
  - Par ordinateur (Settings › Security › Opening Cleis, et au premier lancement) : le mot de
    passe maître, Windows Hello, ou rien. Pour les deux derniers, une clé de cet ordinateur scelle
    les secrets du compte dans `<coffre>.unlock`, à côté du coffre mais jamais synchronisé.
  - Windows Hello comme KeePassXC : une paire de clés du magasin Windows Hello (dans le TPM s'il y
    en a un) signe un défi aléatoire gardé dans ce fichier ; la signature (RSA PKCS#1 v1.5,
    déterministe), obtenue seulement après l'invite Windows Hello, donne la clé par SHA-256.
    Corrige le défaut S-9 qui avait fait retirer D-66 (D-71) : un programme de la session ne lit
    plus la clé, il devrait passer par l'invite. L'invite, ouverte parfois derrière la fenêtre,
    est remise devant (fenêtre « Credential Dialog Xaml Host »).
  - « Rien » : clé aléatoire scellée par DPAPI pour le compte Windows (tout programme de la session
    peut la lire : l'info-bulle le dit). Cleis s'ouvre seul au lancement. Linux et macOS : pas
    de Windows Hello ; « rien » garde la clé dans un fichier lisible par l'utilisateur seul
    (trousseau macOS à faire quand l'appli Mac sera construite).
  - Clé de récupération : 32 octets aléatoires montrés une fois (base32 de Crockford, groupes de
    4), qui scellent les secrets du compte dans le coffre ; elle ouvre le coffre partout (écran de
    déverrouillage, restauration). Elle n'est pas gardée en clair : « Replace » en fait une
    nouvelle (la maquette disait « Show », impossible sans la garder lisible).
  - Le mot de passe maître peut être retiré (avec une clé de récupération et Windows Hello ou
    « rien » sur cet ordinateur) ; le retrait et une nouvelle clé de récupération passent aux
    autres appareils par la synchronisation. « Set » le remet.
  - Organisation (Security policy › Opening Cleis) : « Master password only », « Master password
    or Windows Hello », « Anything, also nothing » (défaut), et une longueur minimale du mot de
    passe maître (10 par défaut). Droit `Rules` (D-67) pour les changer. Chez le membre, à
    chaque synchronisation : la façon interdite est retirée de l'ordinateur, un mot de passe
    absent ou trop court (vérifié au déverrouillage suivant) est demandé.
  - Reste à essayer sur un vrai Windows Hello (le code Windows est vérifié par clippy, pas
    exécuté ici).

- **D-77 Étiquette de version posée par GitHub Actions** (26/11/2026, demande de l'utilisateur, comme
  Revel) : la session ne peut pas pousser d'étiquette (proxy). Quand l'utilisateur valide une version
  sur son PC, la session pousse `release/vX.Y.Z` sur le commit validé ; `tag.yml` vérifie que la
  version correspond à `Cargo.toml` et que l'étiquette n'existe pas, la pose (auteur Claude, D-41),
  lance `release.yml` sur elle par un `workflow_dispatch` (une étiquette poussée avec `GITHUB_TOKEN`
  ne lance aucun flux, une demande de lancement oui) et retire la branche. Le brouillon reste publié
  par l'utilisateur. Le script `etiquette-vX.Y.Z.bat` reste le secours.

- **D-79 Code PIN de l'organisation** (26/11/2026, demande de l'utilisateur : « un simple pin mis en
  place par l'admin afin d'accéder à l'espace entreprise » ; maquettes 36g, 36h validées). Un seul PIN
  pour l'organisation, fixé par un administrateur (droit « Règles ») et communiqué aux membres.
  Politique : actif ou non, longueur 4 / 6 / 8 chiffres, redemandé après 1 h à 7 jours (8 h par
  défaut), blocage après 3 / 5 / 10 erreurs. Le serveur garde l'empreinte Argon2id du PIN
  (`meta.pin`, jamais envoyée aux applis) ; il le demande à l'ouverture de session (avant la
  vérification en deux étapes, pour ne pas consommer un code) et à tout appel passé le délai
  (`pin_required`) ; il compte les erreurs par membre (`members.pin_fails`) et bloque au seuil
  (`pin_locked`, sessions fermées) jusqu'à « Débloquer le code PIN » d'un administrateur ou
  `cleis-server unlock-pin` (dernier administrateur bloqué). Un PIN donné ouvre l'appareil pour le
  délai (`pin_ok`). Changer de longueur efface le PIN : à redéfinir. L'administrateur qui le fixe
  n'est pas interrogé sur son appareil. Dans l'appli, les éléments, contacts et dossiers de
  l'organisation sont masqués tant que le PIN n'est pas donné ; sa section de la barre latérale
  porte un cadenas et montre la carte du PIN à la place de la liste.
  - Écart à la maquette 36g : une ligne « Définir le code PIN » (case + « Définir ») a été ajoutée,
    la maquette ne montrait pas où saisir le PIN.
  - Limite : la copie locale reste déchiffrable par la clé du coffre ; le PIN protège l'accès au
    serveur (synchronisation) et l'affichage, pas le fichier. Une protection du fichier
    demanderait de sceller les clés des espaces avec un secret remis par le serveur après le PIN.

- **D-78 Où vivent les données d'une organisation** (26/11/2026, demandes de l'utilisateur ;
  maquettes 36f, 36i validées). À la création, trois choix : **serveur sur le NAS** (défaut),
  **serveur sur cet ordinateur** (D-63, existant), **dossier partagé** sans serveur (SharePoint
  synchronisé par l'appli OneDrive, Google shared drive par Google Drive pour ordinateur, partage
  NAS, SFTP). Le coffre personnel garde par défaut un dossier partagé (places D-50, D-65).
  - Serveur sur le NAS : Cleis se connecte en SSH (adresse, port, administrateur, mot de passe,
    jamais gardé) et regarde le système. **QNAP (QTS / QuTS hero)** : paquet **Cleis Server
    (.qpkg)** envoyé par SFTP puis installé par `sh paquet.qpkg` : il apparaît dans l'App Center
    (sans signature QNAP : avertissement affiché par QTS), QTS le démarre avec le NAS ; données sous
    `.qpkg/CleisServer/data`. **Autre Linux** (Synology, serveur) : exécutable statique + service
    systemd (`cleis-server install`). **Docker** seulement s'il est déjà présent et qu'aucune des
    deux voies ne convient : rien n'est ajouté au NAS pour Cleis (demande de l'utilisateur). Le
    NAS de l'utilisateur : QNAP TS-863U-RP, AMD GX-420MC (x86-64, AES-NI), QTS 5.2.11 : paquets
    construits pour x86_64 et arm_64.
  - Dossier partagé : pas de serveur ; chaque appli tient une copie de l'état de l'organisation
    rejouée depuis le dossier. Chaque membre écrit seulement dans son sous-dossier (aucun conflit
    de synchronisation entre deux écrivains) des opérations signées (Ed25519) : les requêtes de
    l'API du serveur, rejouées par toutes les applis dans le même ordre (date, membre, numéro) avec
    les mêmes contrôles de droits que le serveur ; une opération refusée est ignorée partout. Les
    lignes restent scellées comme sur le serveur. Retrait d'un membre : appliqué à la synchro
    suivante, ses espaces rechiffrés ; retirer aussi son accès au dossier (SharePoint, NAS).
    Invitation : l'administrateur publie la clé publique dérivée du code ; le nouveau membre signe
    sa demande avec elle (le code ne passe jamais par le dossier). Le code PIN (D-79) n'y est que
    local (pas de serveur pour compter les erreurs).

- **D-80 Compte** (26/11/2026, maquettes 36b–36d validées). Settings › Account et « Sign in » au
  premier lancement sont l'entrée simple de la place de synchronisation (D-50, D-65) : le fichier
  coffre scellé porte les éléments, les réglages, les adhésions aux organisations, et chaque
  synchronisation est une version. GitHub (dépôt privé + jeton) fonctionne ; Microsoft (OneDrive,
  dossier d'application Graph) et Google (drive.appdata) sont affichés grisés tant que Cleis n'est
  pas enregistré chez eux (« En suspens » 4 ; l'utilisateur : « on verra au moment venu »).
  - Écarts à la maquette 36c : « Ce qui vous suit » est montré par des coches, pas des interrupteurs
    (tout voyage dans le même fichier scellé) ; la liste des ordinateurs viendra avec un registre
    des appareils dans le coffre.

- **D-81 Retours sur la 0.2.2** (27/11/2026, demandes de l'utilisateur). Accent par défaut bronze
  `#977327` (« moins agressif ») : 4:1 sur la page sombre, 3,8:1 sur la claire, donc le même dans les
  deux thèmes ; un coffre qui garde l'ancien ocre par défaut `#e0a93b` passe au bronze
  (`Preferences::upgraded`), une couleur choisie reste. « Renew soon » masqué par défaut dans la barre
  latérale (`DEFAULT_SHORTCUTS`). « New item » devient « New password » (bouton, menu, nom du nouvel
  élément). Ouverture sans rien (D-76) : cadenas ouvert en haut. Survol d'un onglet : la lumière
  s'arrête à 8 px de l'onglet actif, dont le contour déborde chez ses voisins (vérifié à 100, 125 et
  150 %). Réglages : plus de phrase sous un choix (Account, Sync & backups), tout en info-bulle
  (charte §1.5, rappel de l'utilisateur).
  - Constat : le mot de passe maître, l'élément « New Item » vide et les sauvegardes vus après
    l'installation de la 0.2.2 étaient le coffre des essais déjà présent sur le PC
    (`%APPDATA%\matv-studio\Cleis\data`) ; l'installateur ne porte que les programmes. D'où l'absence
    du premier lancement (36d), qui ne paraît que sans coffre.
  - Clic droit sur un élément : fonctionne dans la liste (vérifié par de vrais clics sous X11) ; le
    champ mot de passe du panneau de droite n'avait pas de menu : maquette 37o validée.

- **D-82 Maquettes 37a à 37o validées et codées** (27/11/2026). Dossier nommé sur place (« + » de My
  vault, double-clic sur un nom ; Entrée ou clic ailleurs garde, Échap annule, vide = rien) : la boîte
  « New folder » / « Rename » disparaît (reste celle de suppression). Trait gris de 1 px entre deux
  en-têtes de colonne. Point de connexion seul en haut, type en info-bulle (« Local », « GitHub ·
  dépôt »). « Start in » : chaque onglet de coffre quand les coffres ont leur onglet (`vault:<clé>`,
  appliqué après le chargement des organisations). Raccourcis par coffre aussi avec un seul onglet Vault
  (`SidebarShortcuts::split` ; chaque coffre porte Favoris et À renouveler sous son nom, filtres
  `FavoritesOf` / `RenewSoonOf`). Menu du clic droit sur le champ mot de passe du panneau (le champ gardait
  le clic pour le menu du système, vide sous Windows ; vérifié sous X11 par de vrais clics : la liste,
  elle, ouvrait bien son menu). Suppression de toutes les sauvegardes, et du compte (mot de passe maître,
  ou le mot « supprimer » sans mot de passe ; copie de la place GitHub / SFTP / dossier en option ; fichiers
  du coffre, sauvegardes, apparence, clé de cet ordinateur ; retour au premier lancement).
- **D-83 PIN du coffre personnel** (27/11/2026, maquettes 37e à 37h). Mode d'ouverture `Pin` (D-76) :
  clé = HKDF-SHA256(Argon2id(PIN, sel), secret de l'ordinateur scellé par DPAPI) (`derive_pin_key`, vecteur
  RFC 5869 en essai). Un fichier copié ailleurs ne se force donc pas PIN après PIN (Bitwarden, lui, ne
  protège le PIN que par la dérivation). 4, 6 ou 8 chiffres ; 3, 5 ou 10 essais faux puis le fichier
  `.unlock` est retiré (mot de passe maître ou clé de récupération). Cases de la maquette 36h
  (`screens/pin.rs`). Une règle d'organisation qui admet Windows Hello admet le PIN (libellé « Master
  password, PIN or Windows Hello »).
  - macOS (27/11/2026, D-89) : `protect` scelle avec une clé du trousseau de session. Linux : non scellé
    (Argon2id seul, comme « Rien »).
- **D-84 Connexion GitHub par code** (27/11/2026, maquette 37n, « comme Revel »). Application OAuth
  « Cleis » de matv-studio (Client ID `Ov23li1POERzptJCQDPI`, device flow ; jetons sans expiration :
  « Expire user access tokens » décoché par l'utilisateur). Portée `repo` ; dépôt privé `cleis-vault` créé au
  premier usage (refus d'un dépôt public), fichier `vault.cleis`. Le jeton est gardé par ordinateur
  (`SyncConfig::secret_key`), jamais dans la copie partagée. La place GitHub manuelle (dépôt + jeton) reste
  dans Sync & backups. Contrepartie : `repo` donne accès à tous les dépôts privés du compte.
- **D-85 Raccourcis clavier modifiables** (27/11/2026, maquettes 38, 38b). Paramètres › Shortcuts : ceux du
  système (déplacés d'Autofill) et ceux de l'appli (`APP_KEYS` : verrouiller, nouveau, rechercher, copier
  identifiant / mot de passe / code, dupliquer, corbeille), changés dans `Preferences::app_keys`. Touche
  seule admise pour Suppr et F1–F24 ; Retour arrière : aucune ; conflits signalés « In use » sur les deux
  lignes (le premier de la liste l'emporte) ; menus et info-bulles montrent les touches réglées.
- **D-86 Notes de version en anglais seulement** (27/11/2026, demande de l'utilisateur) à partir de la
  0.2.3 ; les versions publiées gardent les leurs.
- **D-87 Charte** (27/11/2026) : règle « aucune phrase sous un libellé dans les réglages » écrite en 1.5,
  plus les composants nouveaux (nom sur place, PIN, code à saisir ailleurs, point de connexion, ligne de
  raccourci) dans `charte-design-apps.md` et sur le canevas « Charte de design des apps internes »
  (planche « Mouvement et détails »).
- **D-88 Clic droit sans ouverture** (27/11/2026, maquette 37p, demande de l'utilisateur). Le clic droit sur
  une ligne ou une carte (coffre, contacts) ouvre son menu sans changer la sélection ni l'inspecteur :
  seul le clic gauche ouvre un élément. La ligne visée est cernée (`--focus`, 1 px) tant que son menu est
  ouvert, et les raccourcis pressés menu ouvert agissent sur elle (`Session::aimed`), comme le Finder.
- **D-89 PIN : cases partout, trousseau macOS** (27/11/2026, maquettes 36h, 37q). Le PIN de l'organisation
  se saisit dans les cases de 36h (`pin::boxes`), envoyé dès la dernière case ; la longueur vient du refus
  du serveur (`ApiError::pin_length`, champ facultatif : un ancien serveur n'envoie rien, la longueur
  connue en dernier sert, sinon 6) et de la politique reçue (`Local::pin_len`). L'administrateur fixe le PIN
  dans le dialogue de 37f (« Organization PIN », saisi deux fois) au lieu d'un champ. macOS : une clé
  aléatoire de 32 octets dans le trousseau de session (service `studio.matv.cleis`, compte `device-key`,
  crate `security-framework` 3) scelle en AES-256-GCM (`cleis-crypto`, préfixe `CLKC`) les secrets de
  « Rien » et du PIN, comme DPAPI sous Windows ; un fichier écrit sans sceau par une version antérieure
  reste lu tel quel. Trousseau classique et non le trousseau protégé (il demande une signature Apple, D-34) :
  macOS peut demander une fois l'accord après une mise à jour non signée ; refusé, le mot de passe maître
  est demandé.
- **D-90 GitHub sans coffre au premier lancement** (27/11/2026, maquette 37r, retour de l'utilisateur sur
  0.2.3). « Restore › GitHub » sur un compte sans dépôt `cleis-vault` ne crée rien de lui-même : le
  dialogue nomme le compte et propose « Create my vault » (le coffre est créé ici puis, une fois la clé de
  récupération rangée, le dépôt privé est créé et le coffre envoyé), « Other account » ou « Cancel ».
  Après une erreur (code expiré, refus), le bouton devient « Try again » au lieu d'« Open GitHub ».
- **D-91 Retour et avance entre les vues** (27/11/2026, demande de l'utilisateur). Les boutons latéraux de
  la souris (`MouseButton::Navigate`, Windows, macOS, Linux), Alt+← / Alt+→ (⌘[ / ⌘] sur macOS)
  reviennent à la vue d'avant ou repartent à celle d'après : onglet, page de réglages, filtre ou
  portée du coffre, élément ou contact ouvert (`nav.rs`, 50 vues). Les sélections rapprochées (flèches
  dans la liste, < 0,8 s) comptent pour un pas. Écouté pour toute la fenêtre (une barre ou un menu qui
  occulte ne l'arrête pas).
- **D-92 Une seule page « Account »** (27/11/2026, maquettes 39a-39c validées). Paramètres › Account réunit
  le compte (Sign out, Revoke access seulement connecté à GitHub), ce qui était Security (ouverture, double
  authentification, verrouillage, presse-papiers) et Profile (ce que l'organisation sait de vous), puis
  « Delete account » en bas. Plus de rubriques Security ni Profile (anciens noms gardés comme alias de
  page). « Verification code » devient « Two-factor authentication » : c'est un code d'appli
  d'authentification demandé à l'ouverture, en plus du mot de passe ou du PIN. Revoke access : GitHub ne
  révoque une autorisation par l'API qu'avec le secret de l'application (impossible à garder dans une
  appli de bureau) ; Cleis oublie son jeton puis ouvre la page Cleis des réglages GitHub.
- **D-93 « Password »** au lieu de « Master password » partout (anglais et français « Mot de passe »),
  demande de l'utilisateur ; les identifiants internes ne changent pas.
- **D-94 Premier écran en deux temps** (27/11/2026, maquettes 40a-40f validées avec retouches). D'abord
  les trois options seules (« Local account », « Sign in », « Join an organization »), au centre ; une option
  choisie, elles montent (animation 190 ms, ease out quint, de la moitié de la hauteur mesurée de ce qui
  apparaît) et « Unlock with » apparaît dessous ; un clic sur une option les fait redescendre et retire
  le bloc. Connexion GitHub : « Sign in » est l'option choisie pendant le code ; sans coffre sur le compte,
  la carte passe directement à la création (le coffre est envoyé une fois la clé de récupération rangée) ;
  avec un coffre, il s'ouvre sur la même carte (mot de passe ou clé de récupération). L'ancien dialogue 37r
  est retiré. « Restore my vault » (dossier, SFTP) reste en bas du premier temps.
  Compte connecté : sa pastille en haut à droite (à la place de celle du membre d'organisation), menu
  « Sync now », « Account », « Sign out ».
- **D-95 Réglages et boutons** (27/11/2026, demandes de l'utilisateur). Sync & backups : un seul bloc
  « Sync » (la place connectée, « Sync automatically », un trait, puis les places non connectées, sans
  reproposer celle qui l'est). « Personal vault in its own tab » seulement avec une organisation (sinon un
  seul coffre : réglage ignoré). Boutons principaux et destructeurs : survol vers la couleur du texte
  (18 %, plus clair en sombre), appui vers la page (22 %), au lieu d'une opacité de 92 % qui assombrissait
  à peine le bronze.
- **D-96 Sans mot de passe : la clé dans le compte, pas de clé de récupération imposée** (27/11/2026, choix
  de l'utilisateur parmi trois : clé dans le compte / validation par un autre appareil / les deux).
  Un coffre créé sans mot de passe (PIN, Windows Hello, Rien) n'a plus de clé de récupération imposée
  (`Vault::remove_password_only`) ; on peut en créer une plus tard (Account). Tant qu'il n'a pas de mot de
  passe et qu'il est synchronisé avec un compte, sa clé est gardée à côté de lui (`vault.key` : clé de 32
  octets + secrets du compte scellés avec, `remote::AccountKey`) : un nouvel ordinateur se connecte au
  compte et l'ouvre sans rien saisir, puis s'ouvre avec « Rien » (réglable dans Account). Un mot de
  passe posé retire `vault.key`. Contrepartie acceptée : qui entre dans le compte (ou le dépôt) ouvre le
  coffre ; d'où la GitHub App (D-97) et la double authentification du compte GitHub recommandée.
  Premier écran : « Join an organization » ne montre « Unlock with » qu'une fois l'invitation vérifiée ;
  la tête « Sign in » n'a plus de survol au premier temps (elle ne fait rien, ses fournisseurs oui). Un
  dépôt `cleis-vault` vide après connexion passe à la création (comme sans dépôt).
- **D-97 GitHub App au lieu de l'application OAuth** (27/11/2026, accord de l'utilisateur). But : un jeton
  qui n'atteint que `cleis-vault` (permissions Contents lecture-écriture, Metadata lecture) au lieu de
  tous les dépôts (portée `repo`). La création du dépôt par l'application n'est pas sûre sur un compte
  personnel (des retours de 2026 donnent 403 sur `POST /user/repos` avant installation) : parcours prévu,
  essayer la création par l'API, sinon ouvrir `github.com/new` prérempli (privé, `cleis-vault`), puis
  installer l'application sur ce seul dépôt. L'application est créée par l'utilisateur (Client ID et nom
  court à fournir) ; maquette du parcours à faire avant le code.
  - En suspens : dépôt `matv-studio/cleis-vault` à supprimer par l'utilisateur (la session ne peut pas
    supprimer un dépôt) ; enregistrement Microsoft : un compte personnel n'a pas d'annuaire Entra
    (AADSTS50020), il faut un annuaire (essai gratuit Azure) ou le Microsoft 365 de l'entreprise.

- **D-98 L'organisation ne règle que son propre accès** (27/11/2026, demande de l'utilisateur : « un admin
  d'org ne peut pas forcer l'app Cleis à se verrouiller avec son mdp, surtout quand on a des vaults
  personnels » ; maquettes 42a à 42l validées). Le libellé personnel devient « Unlock Cleis with » ; la
  règle « Opening Cleis » (D-76 : façons d'ouvrir permises, longueur du mot de passe) et le verrouillage
  après inactivité imposé à l'appli sont retirés (`UnlockRule`, `master_min_length`, `lock_after_mins`
  de la politique, `enforce_opening`).
  - « Accessing <org> » (Security policy) : accès hors ligne, « Ask for authentication », puis « With » :
    mot de passe (10 caractères au moins) ou PIN (4, 6, 8 chiffres) fixés par un administrateur (droit
    Règles), ou Windows Hello / Touch ID de l'ordinateur du membre ; « Ask again after » (heures depuis la
    dernière saisie), « After inactivity » (minutes sans utiliser Cleis), « Wrong tries before locking ».
    `PinRule` devient `AccessRule` (`#[serde(alias = "pin")]`, ancien PIN lu comme `with: pin`).
  - Seule l'empreinte Argon2id (paramètres par défaut, 64 Mio) quitte l'appli de l'administrateur
    (`/v1/policy/access`, `cleis_server::new_access_secret`) : un dossier partagé ne contient jamais le
    secret en clair. Serveur : il vérifie à la connexion et à `/v1/access/check` (après inactivité), compte
    les erreurs, bloque ; un secret donné est toujours vérifié, même avant l'échéance. Changer de longueur
    ou de façon efface le secret. Windows Hello / Touch ID : vérifié par l'ordinateur du membre (le serveur
    ne demande rien), invite sans clé produite (`opening::hello_check`).
  - Dossier partagé : chaque appli vérifie contre l'empreinte reçue dans l'état (`State.access_secret`,
    jamais envoyée par un serveur) et compte ses propres erreurs ; « Débloquer » d'un administrateur
    date le déblocage (`MemberView.pin_reset`), qui rouvre l'ordinateur bloqué avant. Limite consignée :
    l'empreinte d'un PIN de 4 à 8 chiffres se trouve par essais (Argon2id ralentit : environ 6 jours
    par cœur pour 6 chiffres) ; l'accès reste un masquage, la copie locale se déchiffre par la clé du
    coffre (comme D-79).
  - Logo de l'organisation (Server › Logo : l'image elle-même est le bouton, survol avec signe
    d'envoi, × pour retirer) : PNG carré de 128 px (96 Ko au plus, `/v1/org/logo`), montré sur la
    carte d'authentification avec un cadenas, et en haut à droite à la place du profil quand le coffre
    de l'organisation est affiché.
  - Suppression du serveur par le Super Admin (Server › Delete, nom retapé, export d'abord coché) :
    `/v1/org/delete` efface toutes les tables et les sauvegardes du serveur, puis toute requête répond
    `deleted` (410) ; les applis des membres oublient l'organisation. Serveur sur cet ordinateur : arrêté
    et son dossier supprimé ; serveur ailleurs : ses données effacées, le programme y reste ; dossier
    partagé : les opérations retirées, seule la marque `deleted.json` reste.
  - Unlock Cleis : « Windows Hello » sous Windows, « Touch ID » sur Mac (LocalAuthentication + secret
    du trousseau, clé par HKDF dans `cleis-crypto::derive_device_key`), rien sous Linux.

- **D-99 Couleurs d'accent atténuées ; organisation et coffre personnel séparés** (27/11/2026, demandes
  de l'utilisateur). Les couleurs proposées deviennent atténuées (violet `#494A6A` donné par
  l'utilisateur, les autres à sa saturation et sa luminosité : bleu `#3F5A75`, vert `#48664F`, sarcelle
  `#3F6766`, rouge `#7A4646`) ; une couleur de l'ancienne liste passe à la nouvelle. Les aplats
  (boutons principaux) gardent la couleur choisie, avec l'encre noire ou blanche selon le contraste ;
  les traits et textes d'accent restent relevés à 3,6:1 sur la page (sinon le violet foncé serait
  illisible en thème sombre). Import & export : celui du coffre personnel reste dans My account, chaque
  organisation a le sien (import dans ses espaces, export = sa sauvegarde scellée) ; Encryption de
  l'organisation ne montre plus la ligne « Personal vaults ».
  - En suspens : la charte n'est pas modifiée (aplat tel que choisi) ; « Sync & backups » garde son
    sélecteur « Mine / <org> » (D-67, audit U-15).

- **D-100 Saisie enregistrée en quittant ; ce qui est créé va où est la liste** (27/11/2026, demandes
  de l'utilisateur ; maquettes 43a, 44a, 44b, 45a, 45b validées).
  - Une case d'un inspecteur (élément, contact) n'est plus enregistrée 700 ms après la dernière touche,
    mais quand on la quitte, Entrée, ou quand l'édition se termine (autre élément, autre onglet,
    verrouillage, fermeture : `flush_edits`). Un rechargement venu d'une synchronisation garde les
    cases (et le clavier) si l'élément n'a pas changé ailleurs : « Saved » ne sortait pas du focus,
    c'était le rechargement qui reconstruisait les cases.
  - New password, et les actions du clic droit, vont dans l'organisation affichée (sa section, son
    onglet, un de ses dossiers : `Session::target_space`) ; « New folder » y devient « New space ». Le
    logo de l'organisation reste en haut à droite dans ses dossiers et dans ses contacts.
  - Contacts comme Vault : « My contacts » et chaque organisation sont des sections (tout leur
    contenu), leurs dossiers dessous ; « Uncategorized » rejoint All contacts, Favorites, Birthdays
    soon (contacts hors de tout dossier : l'espace personnel par défaut et, par organisation, un espace
    `unfiled` créé par un administrateur au premier contact ajouté à son niveau, donné à tous les
    membres et à chaque invité). Les dossiers de contacts d'une organisation passent par elle
    (espaces `for_contacts`), un dossier personnel reste personnel.
  - Health › Change ouvre une carte sous le bouton : mot de passe proposé, modifiable, ↻, Annuler,
    Apply ; rien ne change avant Apply.
  - Préférences : les raccourcis de la barre latérale en grille (une ligne par raccourci, une colonne
    par coffre ou « Every vault », Contacts dessous), plus de gélules.

- **D-101 GitHub App, profil de Cleis, droits par espace, colonne Website** (27/11/2026, maquettes 41,
  46a à 46f validées ; GitHub App « cleis-sync » créée par l'utilisateur : Client ID
  `Iv23liCw3sj1xvHc6oUh`, App ID 5954662).
  - Connexion GitHub par la GitHub App (flux par code, sans portée ni secret). Le jeton ne voit que les
    dépôts où l'application est installée : si `cleis-vault` n'est pas atteint, le dialogue montre les
    deux étapes (41a « Create on GitHub » : page `github.com/new` préremplie, privé ; 41b « Install on
    GitHub » : `apps/cleis-sync/installations/new`), puis Cleis regarde toutes les 5 s et se connecte seul.
    Création par l'API tentée d'abord (`POST /user/repos`, refusée aux jetons d'application en général :
    403 → étape 1, 422 → dépôt déjà là → étape 2). Premier lancement : jamais installée sur le compte
    (`GET /user/installations`) → création d'un coffre (40b) ; installée mais dépôt non atteint →
    étape 2, avec « Make a new vault ».
  - Jetons de 8 h renouvelés par le jeton de rafraîchissement (6 mois) : la doc GitHub dispense du
    `client_secret` les jetons du flux par code. Gardés scellés avec le secret de la place
    (`Secret.refresh`, `Secret.expires`) ; renouvelés avant chaque synchronisation et avant
    l'effacement ; refus (6 mois sans usage, accès retiré) → « reconnectez-vous ». Revoke : page
    `settings/apps/authorizations`.
  - Profil de Cleis (`Preferences.profile` : nom, e-mail, photo 96 px JPEG) : l'avatar en haut à droite
    ouvre toujours son menu (Edit profile, Sync now ou « Sign in to sync… », Account, Sign out ou Lock) ;
    « Edit profile » ouvre une carte sous l'avatar. Enregistré une fois pour Cleis et envoyé à chaque
    organisation (`/v1/me`, `ProfileChange.photo`, photo ≤ 24 Kio gardée par le serveur dans `meta`,
    `MemberView.photo` montrée dans Members, Spaces, Profile). Envoyé aussi une fois par session à une
    organisation qui montre autre chose ; le profil d'une organisation modifié dans Account devient
    celui de Cleis. Un seul profil : pas de nom ni d'e-mail différents par organisation (contrepartie
    acceptée). Le formulaire d'adhésion se préremplit avec.
  - Droits par espace (46f) : un clic sur un espace (Settings › Spaces) déroule ses membres, trois cases :
    Access, Edit (ajouter, modifier, corbeille ; vérifié par le serveur), Show passwords (sans : copier et
    remplir ; vérifié par l'appli comme `Perm::See`). Le rôle reste le plafond, l'espace ne fait que
    retirer (`SpaceLimit`, colonnes `access.no_edit` / `no_show`, `MemberChange.limits`,
    `MemberView.limits`, `Session::may`). Administrateurs : tout, cases grisées ; espace réservé : Super
    Admin seulement. Le rôle ne s'édite jamais par dossier (demande de l'utilisateur).
  - Colonne Website (coffre et contacts) : bouton d'ouverture du site comme celui de copie ; boutons de
    cellule au survol plus marqué (fond plus foncé que la ligne, icône éclaircie, sans contour ni
    couleur), icône de copie recentrée. Colonnes libres larges de 150 px au moins ; table plus large
    que le volet : défilement horizontal, en-tête compris.
  - Raccourcis (46e) : les touches dans une case qui se lit comme un champ ; clic = enregistrement,
    Échap annule, Retour arrière = aucun ; plus de bouton « Change ».
  - En suspens : barre de défilement horizontale visible (GPUI n'en dessine pas pour un `div`) ;
    Microsoft / Google : voir la réponse du 27/11 (annuaire personnel Azure gratuit, projet Google Cloud
    sur un compte Gmail personnel, ou dossiers synchronisés OneDrive / Google Drive sans OAuth).

- **D-102 Onglet actif au-dessus, création d'organisation en deux choix, codes de récupération, import
  par département** (27/11/2026, maquettes 47a à 47g validées, retours de l'utilisateur).
  - Onglets : l'onglet actif est redessiné dans une couche au-dessus des autres ; le survol d'un voisin
    couvre toute sa zone cliquable et passe sous la courbe de l'onglet actif (au lieu de s'arrêter à
    8 px de lui).
  - Retour en arrière sur le défilement horizontal de la table (D-101) : l'utilisateur préfère voir
    toutes les colonnes, quitte à les élargir à la main ou à en retirer ; une colonne cachée hors de
    vue est pire pour l'ergonomie. Les colonnes libres n'ont plus de largeur minimale.
  - Contacts : apparition animée de la liste au changement de dossier ou de section, comme le coffre.
  - Clic droit sur la corbeille : Open, Empty trash… (même confirmation que la page Trash).
  - Création d'organisation : deux choix, aucun coché au départ (bouton grisé, info-bulle) : Server
    (Where : NAS, Linux server par SSH, This computer) ou Shared folder (SharePoint, Drive partagé
    Google, partage du NAS, SFTP). Aucune phrase sous un choix : tout en info-bulle. `OrgPlace::None`
    et `OrgPlace::Linux` (installé comme sur un NAS).
  - Codes de récupération (`Entry.recovery`, `RecoveryCode { code, used }`, champ absent des anciens
    coffres) : section du panneau sous la 2FA (masqués jusqu'à l'œil, case « utilisé » qui barre,
    copie et retrait au survol, « + » pour coller les codes d'un site : un par ligne ou séparés par des
    espaces, virgules, points-virgules ; numérotation et doublons écartés), colonne « Recovery keys »
    (restants / total, orange à 2 ou moins), cachée par défaut (Columns) pour ne pas serrer la table ;
    les colonnes intégrées ajoutées par une version plus récente rejoignent celles d'un coffre
    (`with_new_builtins`). L'import CSV reconnaît « recovery codes », « backup codes »…
  - Import CSV : « Department / category » (department, category, folder, team, groupe, pôle…) range
    chaque élément dans le dossier de ce nom (coffre personnel) ou l'espace de l'organisation (pour qui
    a le droit de gérer ; sinon « Folder: X » dans Notes), créé s'il manque ; les colonnes inconnues vont
    dans Notes sous leur nom, après les notes (colonnes techniques d'autres gestionnaires ignorées :
    type, reprompt, favorite…) ; plusieurs identifiants dans une case (« , », « ; », retour à la
    ligne) donnent un élément par identifiant, même nom, mots de passe associés dans l'ordre. Une case
    de mot de passe n'est coupée par « , » ou « ; » que si elle donne autant de mots de passe que
    d'identifiants (un mot de passe peut contenir ces signes) ; un retour à la ligne sépare toujours.


- **D-103 Microsoft multi-locataire par « common »** (27/11/2026, demande de l'utilisateur). Un
  émetteur `https://login.microsoftonline.com/{tenantid}/v2.0` passe par `common` (page de connexion
  donnée aux applis et clés du serveur, `oidc::reach`) au lieu d'`organizations` : comptes pro de tout
  locataire (domaine de l'entreprise) et comptes personnels Microsoft (locataire
  `9188040d-6c67-4c5b-b112-36a304b66dad`, déjà accepté par le filtre `{tenantid}`). Inscription
  Cleis-Sync (locataire personnel de l'utilisateur, ID `ab08c5d7-e197-4b7d-beea-105b96bc68b5`,
  public, sans secret) : `signInAudience = AzureADandPersonalMicrosoftAccount`, adresse de retour
  `http://127.0.0.1` posée dans le manifeste (le portail refuse `http` dans sa case ; le port est
  ignoré). Pour n'accepter qu'une entreprise : l'émetteur de son locataire plutôt que `{tenantid}`
  (`domains` n'est pas fiable en multi-locataire). Reste : un locataire qui interdit le consentement
  des utilisateurs demande qu'un de ses administrateurs accepte Cleis-Sync une fois.

- **D-104 Coffre synchronisé dans OneDrive ou Google Drive** (27/11/2026, demande de l'utilisateur).
  Les connexions Microsoft, Google et GitHub de Cleis servent à synchroniser le coffre (mots de passe,
  contacts…) dans le stockage du compte ; elles ne servent ni à rejoindre ni à créer une organisation
  (la preuve d'identité Google / Microsoft exigée par un serveur d'organisation, D-63, est une autre
  fonction). Compte et e-mail restent facultatifs (coffre local sans compte).
  - Connexion par le navigateur : code d'autorisation + PKCE (RFC 7636), retour sur
    `http://127.0.0.1:<port>` (RFC 8252), comme `oidc.rs` (attente partagée `oidc::wait_code`,
    annulable). Microsoft : `/common`, client public Cleis-Sync (D-103), portées `openid profile email
    offline_access User.Read Files.ReadWrite.AppFolder`. Google : client « Desktop »
    (`1020018847728-…`), portées `openid email drive.appdata`, `access_type=offline` + `prompt=consent
    select_account` (sans quoi pas de jeton de renouvellement). Le secret du client Google (non
    confidentiel pour une appli installée, selon Google) est injecté à la compilation
    (`CLEIS_GOOGLE_CLIENT_SECRET`, secret de CI `GOOGLE_CLIENT_SECRET`), jamais dans git ; sans lui, le
    bouton Google affiche « Not available in this build ».
  - Places `RemotePlace::OneDrive { path, api, account }` (dossier d'application
    `/me/drive/special/approot:/vault.cleis`, accessible à Cleis seul ; écriture conditionnelle
    `If-Match` / `If-None-Match: *` sur l'eTag ; lecture par l'adresse signée
    `@microsoft.graph.downloadUrl`, sans jeton) et `RemotePlace::GoogleDrive { name, api, account }`
    (dossier caché `appDataFolder` ; fichier trouvé par son nom ; Drive n'ayant pas d'envoi
    conditionnel, la version `id:version` est comparée juste avant l'envoi ; création en
    `multipart/related`, mise à jour par `PATCH uploadType=media`). Conflit → lecture, fusion, nouvel
    envoi, comme GitHub. Le jeton (1 h) est renouvelé par le jeton de renouvellement (`Secret.refresh`,
    `expires`), scellé dans le coffre comme les autres secrets de place.
  - Parcours : Paramètres › Account : un clic sur Microsoft, Google ou GitHub le choisit, **Sign in**
    ouvre la page du fournisseur (dialogue « Waiting for … », Open … pour la rouvrir, Cancel) ; le
    coffre ouvert part dans le compte. Premier écran : Sign in › Microsoft / Google retrouve le coffre
    du compte (mot de passe, ou clé du compte D-96 sans mot de passe) ou, s'il n'y en a pas, le crée ici
    puis l'envoie une fois la clé de récupération rangée (`cloud_after`, comme `github_after`).
    **Revoke access** : Google révoque le jeton (`oauth2.googleapis.com/revoke`) ; Microsoft n'a pas de
    révocation par l'appli : Cleis oublie l'accès ici et ouvre la page des applications du compte
    (Remove à côté de Cleis-Sync).
  - Essais : `tests/cloud.rs`, faux Microsoft / Google (jetons, renouvellement, révocation, Graph
    approot, Drive appDataFolder) : connexion depuis Account puis nouvel ordinateur (OneDrive), compte
    Google sans coffre → création puis envoi, jeton expiré renouvelé, révocation, conflits des deux
    côtés.
  - Profil (même jour) : l'e-mail est facultatif même avec une organisation ; sans e-mail dans le
    profil, chaque organisation garde celui qu'elle a (l'appli le renvoie tel quel, pour les serveurs
    d'avant ; le serveur accepte aussi un e-mail vide comme « inchangé »).

- **D-105 Version 0.2.4 : listes par dossier, défilement, saisie** (28/11/2026, maquettes 48a à 48l
  validées avec retouches : pas d'icône sur les lignes de dossier, fond plus clair ; menu de type aligné
  et étroit ; bouton de période sans fond ; étoile pleine après le nom, comme Contacts).
  - Corrections : les colonnes du coffre et des contacts partagent des identifiants (`name`,
    `website`, `notes`) : toute recherche de colonne prend désormais la table (Website dans Contacts
    allumait celle du coffre). Une case de saisie prend le clavier sur tout son cadre (`ui::Input`
    enveloppe celle de gpui-component, dont le cadre gardait un focus à lui). Les colonnes rétrécissent
    en proportion de leur largeur, sans minimum, au lieu de sortir de la fenêtre (le retour de D-102
    n'avait pas été essayé dans une fenêtre étroite avec le panneau ouvert).
  - Lignes de dossier (All items, un coffre, All contacts, My contacts, une section d'organisation) :
    éléments groupés par dossier dans l'ordre de la barre latérale (`Session::space_ranks`), une ligne
    au fond `surface-raised` avant chaque dossier (« Coffre › Dossier » quand la liste mêle plusieurs
    coffres), clic droit : menu du dossier. Préférences › Lists › Folder lines, activé par défaut.
  - Recherche : × à droite dès qu'il y a du texte, Échap vide la case (`ui::search_box`).
  - Type d'un e-mail, d'un téléphone… : menu de tous les types, le courant coché, aligné sous le
    bouton (`ContactMenu::Kind`). Téléphones au format officiel de chaque pays (port Rust de
    libphonenumber, choix de l'utilisateur) ; un numéro sans indicatif est lu comme français et gardé
    national (`cleis_core::phone`). Mise en forme à l'enregistrement et à l'affichage ; `tel:` sans
    espaces (RFC 3966).
  - Calendrier du coffre sur l'anniversaire et les colonnes date des contacts ; « No year » garde le
    jour et le mois.
  - Icône de dossier : clic droit › Icon, 30 icônes dessinées pour Cleis, Default. Gardée dans les
    informations scellées de l'espace : un dossier personnel l'a dans le coffre, l'icône d'un espace
    d'organisation (admins) est envoyée comme un renommage et vue par tous les membres.
  - Prix : la case garde le montant, la période est un bouton texte à sa droite (mois ↔ an ; trimestre
    et paiement unique repassent au mois ; sans période : compté une fois l'an, affiché « / year »).
  - Barre de défilement sur toutes les zones longues (charte § 4 : pilule `text-faint`, survol
    `text-muted`) ; clic molette : ancre, défilement d'autant plus rapide que le pointeur s'en éloigne,
    arrêt au clic ou Échap, ou au relâchement s'il a été tiré (`scroll.rs`).
  - Fill best match : nouveaux motifs « Same site » (même domaine enregistrable, liste publique des
    suffixes, crate `psl`) et « Name » (le nom du site dans le nom de l'élément) ; Quick Access les
    présente en tête (« Most likely ») avec leur motif ; ils ne remplissent jamais seuls.
  - Connexion en deux pages : après l'identifiant, si Tab n'atteint pas un champ mot de passe, retour à
    l'identifiant (Shift+Tab : Entrée n'est jamais pressée sur le lien atteint), Entrée, puis attente
    (10 s) que la page suivante mette le clavier dans son champ mot de passe ; sinon le reste attend le
    raccourci suivant comme avant.

- **D-106 Une seule branche, `main`** (28/11/2026, demande de l'utilisateur). Plus de branches de
  travail, de PR ni de fusions : chaque lot est commité et poussé sur `main`. `main` a reçu tout
  `feat/full-app` (une fusion locale reprend le commit de fusion de la PR #2, sans changer un fichier) ;
  les branches `feat/full-app` et `build/full-app` sont à supprimer par l'utilisateur (le proxy de la
  session refuse la suppression d'une branche). Les flux qui demandaient une
  branche passent par un déclenchement à la main sur `main` : build d'essai (`release.yml`), étiquette
  (`tag.yml`, version + commit), notes (`notes.yml`, version). La CI ne tourne plus que sur `main`.
- **D-107 macOS dans chaque version, Apple silicon et Intel** (28/11/2026, demande de l'utilisateur).
  Le dépôt est public : les runners standard hébergés par GitHub, macOS compris, ne coûtent aucune
  minute (la note « minutes payantes » datait du dépôt privé). `release.yml` construit, sur une
  étiquette, dans l'ordre demandé : serveurs (Linux, QNAP) > Windows > macOS Apple silicon (`macos-15`)
  > macOS Intel (`macos-15-intel`), un à la fois, et joint tout au brouillon :
  `Cleis-<ver>-<sha>-macos-{arm64,x64}-unsigned.zip` (+ `.sha256`), l'architecture vérifiée par `lipo`.
  Sur `main` (build d'essai), macOS reste sur demande (`inputs[macos]=true`) pour ne pas allonger
  l'attente. Pourquoi un runner Intel plutôt qu'une compilation croisée sur Apple silicon : le binaire
  est construit par la chaîne native de l'architecture. En suspens : `macos-15-intel` est la dernière
  image Intel de GitHub (jusqu'à août 2027) ; ensuite, compiler `x86_64-apple-darwin` sur le runner
  Apple silicon. Pas de signature Apple (adhésion payante, non demandée).
- **D-108 Peu de fichiers par version** (28/11/2026, demande de l'utilisateur : « bien trop
  d'installateurs »). Une version porte : le setup Windows (+ son `.sha256`, lu par le programme de
  mise à jour des copies installées, D-74), un zip macOS par architecture, une archive serveur
  `Cleis-Server-<ver>-<sha>.zip` (Linux x64 et ARM, paquets QNAP, guide, licences) et `SHA256SUMS`
  (empreintes de tous les fichiers ; choix de l'utilisateur plutôt que les seules empreintes affichées
  par GitHub). Les serveurs qu'un NAS demande (`cleis-server-{x86_64,arm_64}`, `.qpkg`) sont dans le
  setup Windows (déjà, D-78) et désormais dans le dossier `server/` des zips macOS. Si `server/`
  manque (binaire macOS déplacé seul), `nas::package_bytes` lit `SHA256SUMS` de sa version, y trouve
  l'archive serveur, la vérifie et en sort le fichier (crate `zip`, deflate par flate2) ; pour une
  version d'avant (≤ 0.2.4 première édition), l'ancien chemin (`<fichier>` + `.sha256`) reste.
  Abandonné : les `.tar.gz` Linux et les binaires nus par version.
- **D-109 macOS : Cleis.app dans une image disque** (28/11/2026). Les zips de la D-107 portaient un
  programme nu (ouvert dans le Terminal, sans icône ni nom d'appli, rien à glisser dans Applications) :
  repris tels quels d'un ancien flux sans les remettre en question. Désormais, par architecture,
  `Cleis-<ver>-<sha>-macos-{apple-silicon,intel}.dmg` : `Cleis.app` (`packaging/macos/Info.plist`,
  identifiant `studio.matv.cleis` comme l'agent de connexion et le trousseau, icône
  `packaging/macos/Cleis.icns` tirée du logo clair par `design/tools/logo.sh`, `cleis-server` dans
  `Contents/MacOS`, les serveurs d'un NAS dans `Contents/Resources/server`, que `nas.rs` lit), signée
  ad hoc (`codesign -s -`, de l'intérieur vers l'extérieur, vérifiée aussi une fois l'image montée),
  et le raccourci Applications. Système minimal : 11.0 (Apple silicon), 10.15 (Intel), aussi en
  `MACOSX_DEPLOYMENT_TARGET`. Deux images plutôt qu'une universelle : choix de l'utilisateur.
  `hdiutil` réessayé (« Resource busy » connu sur les Mac de GitHub). En suspens : sans Developer ID
  ni notarisation (adhésion payante), la première ouverture passe par Réglages › Confidentialité et
  sécurité › Ouvrir quand même ; aucun essai sur un vrai Mac de ce côté.

- **D-110 Plusieurs emplacements de synchro, dossier choisi dans OneDrive / Google Drive** (28/11/2026,
  demande de l'utilisateur ; maquettes 49f à 49k validées). Sync & backups ne liste plus les places
  non utilisées : celles en service, puis une ligne « Add a place » (Google Drive, OneDrive, Folder,
  GitHub, SFTP). Le premier emplacement est le principal (`SyncConfig` : `place`, `remote`…), les
  suivants sont des copies (`SyncConfig::copies`, `CopyPlace` : id, secret propre
  `place_secret:<appareil>:<id>`, copie locale `<coffre>.remote-<id>`), fusionnées juste après le
  principal à chaque synchro (et au verrouillage, `remote_sync_detached`) ; « Make main » échange ;
  déconnecter le principal promeut la première copie. Pourquoi des fusions plutôt qu'un simple
  envoi : rien ne se perd si un autre appareil a écrit sur une copie. La boucle réseau commune est
  `sync::remote_round` (renouvellement du jeton, trois essais).
  Dossier choisi : la case « Custom folder » de la fenêtre de connexion relance la connexion avec un
  accès plus large, seulement si elle est cochée (le parcours par défaut ne change pas, demande de
  l'utilisateur). OneDrive : portée `Files.ReadWrite`, dossiers listés dans Cleis
  (`cloud::onedrive_folders`, « Cleis » proposé en haut), fichier sous `/me/drive/root:/<dossier>/`.
  Google : portée `drive.file` seule et le sélecteur de Google pour applis de bureau
  (`trigger_onepick`, `allow_folder_selection`, dossiers seulement), retour `picked_file_ids` ;
  nom du dossier et compte lus par l'API (`gdrive_picked`). Écartée : une liste des dossiers Google
  dans Cleis, qui demande une portée « restreinte » (vérification Google, avertissement, 100
  comptes) : choix de l'utilisateur. Réglages faits par l'utilisateur dans Google Cloud : portée
  `drive.file` ajoutée (28/11) ; API Google Picker à activer. `RemotePlace::{OneDrive,GoogleDrive}`
  ont `folder: Option<DriveFolder>` (absent : dossier d'application, comme avant).
- **D-111 Listes, préférences, sauvegardes, départ d'une organisation** (28/11/2026, maquettes 49a à
  49e, 49i, 49l validées). Filtre : groupe « Show » (Favorites, With recovery keys). Lignes de
  dossier : plus de « › » ; le coffre à droite près du nombre, et seulement quand la liste mêle
  plusieurs coffres (`Session::mixes_vaults`). Préférences : Appearance (avec Folder lines,
  Language, Currency), Startup (Start in propose toujours My vault), Navigation (coffres, onglets,
  raccourcis). Sauvegardes : les 5 dernières, « Show N more », suppression une à une après
  confirmation. Quitter une organisation est refusé au seul membre qui peut inviter (personne ne
  pourrait le faire revenir : constaté sur un dossier partagé) : Members ou suppression de
  l'organisation à la place (`OrgSession::others_can_invite`, `Confirm::alt`). Traduction : une
  clé peut porter un contexte après `@@` (`Copy@@place` : « Copie », pas « Copier »).
- **D-112 Remplissage : connexion en une page d'abord** (28/11/2026, bug de la 0.2.4). Le focus lu
  60 ms après Tab désignait encore le champ e-mail dans les navigateurs : la connexion passait pour
  « en deux pages » (Maj+Tab, Entrée, formulaire envoyé sans mot de passe). Le focus est relu jusqu'à
  600 ms ; sinon le champ mot de passe visible de la fenêtre reçoit le clavier (UI Automation,
  `IsPassword`) ; seule une page sans champ mot de passe est en deux pages ; sans recherche
  possible, rien n'est envoyé. Un seul remplissage à la fois : un second appui interrompt l'attente
  du premier et reprend où il s'est arrêté (avant : deux remplissages tapaient lettre à lettre en
  alternance). Raccourcis globaux : `global-hotkey` 0.10 ne garde que le premier gestionnaire
  (`OnceCell`), un raccourci changé restait muet jusqu'au redémarrage : un seul gestionnaire qui
  lit la route courante (`hotkeys::route`).

- **D-113 Connexion avec un autre compte : étiquettes** (28/11/2026, demande de l'utilisateur ;
  proposition B de la maquette 50b retenue, avec ses changements : Password par défaut, Google en
  rouge orangé, roue chromatique pour une étiquette nouvelle, pas de lien vers l'élément du compte).
  Champ « Sign in » sous le mot de passe de l'inspecteur : Password, ou une étiquette dont la puce
  colorée prend la place du mot de passe dans la liste et dans l'inspecteur (`Entry::sign_in`,
  `SignIn { label, color }`, absent des anciens coffres). Les étiquettes sont celles de
  l'utilisateur : préréglages (Google `#e5683c`, Microsoft, Apple, GitHub, SSO) jusqu'au premier
  changement, puis sa liste (`Preferences::sign_in_labels`) ; s'y ajoutent celles trouvées sur les
  éléments (faites par un autre membre). Couleur : une des six du code couleur de la charte (nom,
  suit le thème) ou la sienne (`#rrggbb`, la roue de l'accent, `WheelFor`). Couleur et nom sont
  aussi écrits dans l'élément : les autres membres voient la même puce sans la liste de l'auteur.
  Renommer ou recolorer change les éléments qu'on a le droit de modifier ; un nom déjà pris fusionne
  les deux ; supprimer une étiquette utilisée demande confirmation et rend Password à ses éléments
  (le mot de passe gardé n'est jamais effacé). Le rapport de santé ignore le mot de passe et le 2FA
  de ces éléments ; le remplissage tape l'identifiant seul, sans Entrée. Écartées : liste fixe de
  méthodes (A, pas d'autres fournisseurs) et lien vers l'élément du compte (C, refusé).
- **D-114 Santé : trouver un mot de passe** (28/11/2026, maquettes 50d, 50e validées). Une case
  masquée (œil pour l'afficher, × pour vider) liste les éléments dont le mot de passe actuel est
  celui tapé, dans le coffre et l'espace choisis, avec leurs problèmes, Coffre › Dossier, la date et
  « Change » ; sinon « No item uses this password ». Comparaison par empreinte comme pour les
  réutilisés (`health::using_password`), texte gardé seulement dans la case. Les anciens mots de
  passe (historique) ne sont pas cherchés : l'élément en a déjà changé.
- **D-115 Sync & backups de chaque organisation** (28/11/2026, maquette 50f validée). Une page par
  organisation dans ses réglages (droit Backups, D-67 ; `org::SYNC_PAGE`), sous Server ; la page de
  My account ne bascule plus vers l'organisation. Comme pour les sauvegardes personnelles : les 5
  dernières, « Show N more », corbeille au survol de la ligne avec confirmation (D-111 ; la
  corbeille des sauvegardes personnelles passe aussi au survol). Au passage : le voile des
  dialogues (`scrim`, confirmation, GitHub, OneDrive / Google Drive, suppression du compte)
  arrête le clic ; avant, confirmer cliquait aussi la ligne de la liste sous le bouton.

- **D-116 Fenêtre du .dmg : la première ouverture expliquée** (28/11/2026, maquettes 51c, 51d
  validées ; pas d'adhésion Apple, donc pas de notarisation). La fenêtre de l'image disque montre
  « Glisser Cleis dans Applications » puis les trois étapes de la première ouverture, en anglais et
  en français, avec des mots justes sur chaque macOS depuis 10.15 (« fermez le message » : Terminé,
  Annuler ou OK selon la version) et un raccourci `Privacy & Security.webloc` qui ouvre le volet où
  est « Ouvrir quand même » (adresse `x-apple.systempreferences:com.apple.preference.security?General`,
  à vérifier sur un Mac). Pourquoi un texte fixe : Finder ne change pas l'image de fond selon la
  langue et rien du .dmg ne s'exécute avant l'autorisation. Fond clair : sur une image de fond,
  Finder écrit les noms en noir. Construit par `dmgbuild` 1.6.7 (sans piloter Finder) avec
  `packaging/macos/dmg_settings.py` ; l'image (1× et 2× en TIFF) vient de
  `design/tools/dmg_background.py`.
- **D-117 Mac : remplissage par l'Accessibilité, comme sous Windows** (28/11/2026, retours de
  l'utilisateur sur un MacBook Pro Intel). Remplissage désactivé par défaut sur Mac ; l'activer
  sans l'autorisation Accessibilité laisse l'interrupteur éteint et fait clignoter doucement la
  ligne Accessibilité (contour de l'accent, plus vif) ; dès que l'autorisation fonctionne, le
  remplissage s'allume seul. « Fonctionne » = une vraie requête d'Accessibilité réussit
  (`AXIsProcessTrusted` peut répondre oui pour un accord périmé : une app signée ad hoc change
  d'identité à chaque mise à jour, il faut la retirer avec − puis la rajouter, dit en info-bulle).
  Au déverrouillage, un Mac sans autorisation repasse le remplissage à off et le dit. Lu par
  l'Accessibilité (`platform/macos_ax.rs`) : titre de la fenêtre, adresse de la page (Safari,
  Chromium avec `AXManualAccessibility`, Firefox), type du champ, champ mot de passe de la page.
  « Fill best match » dans un navigateur dont l'adresse n'a pas pu être lue ouvre Quick Access au
  lieu de choisir sur le titre. Quick Access sur Mac : panneau qui prend le clavier sans ramener
  Cleis devant, fermé quand une autre app passe devant ; fermé en deux temps (clavier rendu et
  fenêtre cachée, puis fermée 200 ms après) : la fermeture immédiate faisait planter AppKit sur un
  MacBook Pro à Touch Bar (`_NSTouchBarFinderObservation`, deux rapports de plantage). En suspens :
  une signature par certificat auto-signé garderait l'autorisation d'une version à l'autre
  (exigence désignée stable), demande un secret de dépôt ajouté par l'utilisateur.
- **D-118 Verrouillé : Windows Hello / Touch ID sans clic** (28/11/2026). Cleis verrouillé et
  ouvert par Windows Hello / Touch ID sur cet ordinateur : passer la fenêtre devant demande Hello
  tout seul (une fois tant qu'on ne la quitte pas) ; un raccourci de remplissage demande Hello,
  ouvre le coffre pour ce remplissage seulement et le reverrouille après (ou à la fermeture de
  Quick Access ; une page de mot de passe ou un 2FA attendus le gardent ouvert jusqu'à leur
  échéance). Avec un code de vérification à l'ouverture, Cleis s'affiche à la place. Au passage :
  la notification d'activation nomme Touch ID sur un Mac (elle disait Windows Hello) ; le texte
  sélectionné dans les cases prend la couleur d'accent (40 %).

- **D-119 Inspecteur : l'essentiel, puis « Add a field » ; clés de licence** (28/11/2026,
  maquettes 52a–52c). Par défaut : Website, Username, Password, Sign in, Notes. Les autres champs
  (2FA, Recovery keys, License keys, Subscription, colonnes de l'espace) s'affichent quand ils
  contiennent quelque chose, entre Sign in et Notes dans un ordre fixe, ou quand on les ajoute par
  « + Add a field » (menu des champs encore cachés, puis « New column… »). Un champ ajouté et
  laissé vide disparaît en quittant l'élément ; pas de bouton « retirer le champ » (on n'efface
  pas des clés par erreur). « Off » seul (abonnement arrêté, rien d'autre) reste dans la pastille
  de la liste. License keys : clés produit (`Entry::license_keys`, scellées comme le reste),
  masquées, l'œil les montre (rapporté à l'organisation comme un mot de passe vu), collées une par
  ligne (numérotation et doublons ignorés), copiées ou retirées au survol ; colonne cachée qui
  donne leur nombre ; import CSV (« license key », « clé de licence », « numéro de série »…). Le
  nombre « Licenses » reste celui du coût annuel. Au passage : colonnes par défaut Name, Username,
  Password, 2FA, Website, Subscription, Price, Renewal (Licenses, Yearly cost, Notes, Space,
  Recovery keys cachées) ; un clic sur le total en bas à droite passe de l'année au mois ; un clic
  sur l'élément ou le contact ouvert le referme.
- **D-120 « Renew soon » automatique** (28/11/2026). Un abonnement Active dont la date de
  renouvellement approche s'affiche « Renew soon » : 7 jours avant pour un abonnement mensuel,
  14 pour un trimestriel, 21 pour un annuel ou de période inconnue (demande de l'utilisateur, même
  jour, à la place de 30 jours pour tous) ; la date passée, il redevient
  « Active ». L'état enregistré ne change pas : le calcul (`Entry::status`) sert à la pastille, au
  filtre, au raccourci de la barre latérale, aux compteurs, au tri et à la colonne. « Renew soon »
  ne se choisit plus à la main ; un ancien « Renew soon » sans date s'affiche « Active ».
- **D-121 Plusieurs abonnements sur un élément** (28/11/2026, maquettes 53a, 53b). Le premier reste
  dans les champs de l'élément (nommé par `plan_name`), les suivants dans `more_plans` (nom, état,
  prix et période, licences, renouvellement). « Add a field › Subscription » en ajoute un ; dès
  qu'il y en a deux, chaque titre se renomme sur place et chaque bloc a son ×, le premier retiré
  laissant sa place au suivant ; un abonnement ajouté et laissé vide disparaît en quittant
  l'élément. Liste : Price = leur total (licences comptées) ramené à la période du premier, Licenses
  vide (le coût annuel les additionne alors exactement), Renewal = la prochaine date, Subscription =
  l'état le plus urgent (Renew soon, Active, Pending, Free, Off). Pourquoi pas un tableau unique
  d'abonnements : les anciens coffres, les formules, l'import et les colonnes lisent les champs
  existants sans changement.
- **D-122 Date de renouvellement qui avance seule** (28/11/2026). Un abonnement Active facturé au
  mois, au trimestre ou à l'année dont la date est passée avance d'autant de périodes que
  nécessaire (jour gardé, ou dernier du mois), à l'ouverture du coffre puis à chaque nouveau jour,
  dans les éléments qu'on peut modifier (la synchronisation porte la date aux autres). Off, Free,
  Pending et paiements uniques ne bougent pas.
- **D-124 Mac : connexion d'un navigateur trouvée du premier coup** (28/11/2026). Retour sur le
  build 8ffd3d6 : Fill best match tapait l'identifiant puis attendait un second appui pour le mot
  de passe. Deux causes corrigées : la page d'un navigateur Mac répond « inconnu » un instant
  pendant que Tab déplace le clavier, et l'attente s'arrêtait là (elle attend désormais le champ
  mot de passe, comme sous Windows) ; la recherche du champ parcourait toute la fenêtre (barres du
  navigateur comprises) en 600 ms et manquait le formulaire d'une grande page. Elle part
  maintenant de la page (`AXWebArea`, remontée depuis l'élément qui a le clavier) et demande ses
  champs en un appel (`AXUIElementsForSearchPredicate`, `AXTextFieldSearchKey`, la recherche de
  VoiceOver que Chromium, Safari et Firefox servent), puis garde un champ sécurisé actif et
  visible (taille non nulle). Sans cette recherche : parcours de la page seule, 2,5 s au plus.
- **D-125 Mac : mot de passe collé dans son champ** (28/11/2026 ; remplacé par D-127, le collage
  est retiré). Retour sur le build 53ff121 :
  sur g2a.com (une page) le site répondait « Saisissez un mot de passe valide », et sur une
  connexion en deux pages la page du mot de passe restait vide. Un champ mot de passe allume
  l'entrée sécurisée de macOS (Secure Input), et les caractères envoyés avec leur texte (ce que fait
  `enigo` : `CGEventKeyboardSetUnicodeString`) n'y arrivent pas ; coller y arrive (constat
  identique chez Keyboard Maestro). Sur Mac, quand le champ qui a le clavier est un champ mot de
  passe, la valeur est collée : presse-papiers marqué pour les outils d'historique
  (`exclude_from_history` : type « concealed » de nspasteboard.org ; historique et nuage exclus
  sous Windows), puis remis à son contenu d'avant 400 ms après (ou vidé). Le reste se tape comme
  avant. Au passage : le flux de build accepte `only` (`mac-intel`, `mac-apple-silicon`) pour un
  seul build Mac sans Windows (essai rapide).
- **D-126 Journal des remplissages sur Mac** (29/11/2026). Le correctif D-125 n'a rien changé
  chez l'utilisateur, et sans Mac ici chaque correction restait une hypothèse. Sur Mac, chaque
  remplissage écrit ses étapes dans `~/Library/Logs/Cleis/autofill.log` (visible dans
  Console.app ; jamais de valeur : programme, champ qui a le clavier avec son rôle et sous-rôle
  d'Accessibilité, Secure Input allumé ou non, touches envoyées, collage, recherche du champ mot
  de passe), ramené sous 512 Ko (l'ancien gardé en `.old.log`).
- **D-127 Mac : l'arbre d'Accessibilité de Chromium demandé avec le bon drapeau** (29/11/2026).
  Le journal (D-126) d'un essai dans Brave l'a montré : l'application ne donnait aucun élément
  focalisé (erreur -25212) ni de page (`AXWebArea`) ; Cleis prenait donc chaque connexion pour une
  connexion en deux pages (Maj+Tab, Entrée : g2a.com répondait « mot de passe non valide »), puis
  attendait 10 s un champ qu'il ne pouvait pas voir. Cause : `AXManualAccessibility` est le drapeau
  d'Electron ; Chromium (Chrome, Brave, Edge…) construit son arbre quand un lecteur d'écran met
  `AXEnhancedUserInterface` sur l'application. Cleis met les deux et les laisse allumés : remis à
  leur valeur après chaque remplissage, Brave défaisait son arbre et le suivant attendait de
  nouveau environ 2 s (journal du 29/11 ; contrepartie : un gestionnaire de fenêtres peut animer
  moins vite les fenêtres de ce navigateur). Rien n'est attendu avant de taper l'identifiant (une
  première version attendait l'élément focalisé, 1,5 s deux fois par remplissage : la page ne le
  montre qu'une fois le clavier déplacé). Après Tab, dans un navigateur, un champ « inconnu » veut
  dire « page pas encore lisible » : Cleis attend jusqu'à 3 s qu'elle dise ce qui a le clavier,
  au lieu de conclure à une connexion en deux pages (le journal du 29/11 montre g2a.com envoyé
  une première fois sans mot de passe pour cette raison). Le même journal montre un mot de passe
  tapé dans le champ de Brave, Secure Input allumé, et arrivé : le collage de D-125 n'était pas la
  cause et il est retiré (les valeurs restent tapées) ; le presse-papiers du mode « Paste » garde
  l'exclusion des historiques et sa remise en état.
- **D-123 Éléments de même nom regroupés** (28/11/2026, maquettes 53c–53e). Dans un même dossier,
  les éléments de même nom (casse et accents à part) tiennent sur une ligne : l'icône devient « › »
  au survol, « ⌄ » ouverte ; nombre de comptes dans Username, site commun, état le plus urgent,
  prix additionnés, prochain renouvellement, coût annuel de tous. Un clic ouvre ou ferme, gardé dans
  les préférences (`open_groups`) ; la recherche et la sélection ouvrent le groupe concerné. Les
  comptes s'affichent en retrait, nommés par leur identifiant. Pas de regroupement en cartes, en
  « My order » ni en personnalisation. Réglage Preferences › Appearance « Group same names »,
  activé par défaut.

- **D-128 Pas d'onglet Projects** (29/11/2026, retour sur les maquettes). Un projet est une ligne
  d'une table de la bibliothèque, sa page porte tâches, fichiers et notes ; ses tâches datées vont
  au calendrier. Les écrans de l'onglet Projects du premier tour restent en « Backup » sur le
  canevas. Pourquoi : c'est l'usage réel de l'équipe (table « Projets » de Notion + plannings).
- **D-129 Calendrier sans grille horaire par défaut** (29/11/2026). Cartes fines par jour (titre,
  heure éventuelle, durée, photos), mois en cartes, bascule Weekends (bande repliée). Barres
  séparées `Day · Week · Month` et `Grid · Agenda · Team` ; Team = une ligne par personne avec sa
  charge. L'écran « trouver un créneau » est retiré (disponibilités dans la création d'un
  événement). Pourquoi : le pôle stratégie planifie en durées, pas en heures.
- **D-130 Couleur sur la barre gauche seulement** (29/11/2026). Corps des cartes neutre (6 % de la
  couleur), « From Cleis » d'une seule couleur réglable par catégorie, colonne de droite limitée à
  mes tâches, photos à la place des initiales. Pourquoi : « des couleurs dans tous les sens ».
  En suspens : report dans la charte après validation des maquettes.
- **D-131 Calendriers des collègues et événements d'équipe** (29/11/2026). Collègues cochés un à
  un (ou par groupe enregistré) depuis un sélecteur avec recherche ; c'est ce réglage qui montre
  mon calendrier chez les autres. Calendrier « Team » (renommable) pour toute l'organisation ;
  événements « Selected people » vus des participants et de qui affiche leur calendrier (règle
  d'affichage, pas de secret : le confidentiel va dans un espace restreint). En suspens : défaut
  du partage de mon calendrier (proposé : membres de l'organisation, privés toujours cachés).
- **D-132 « Pages » renommé, fichiers dans la bibliothèque** (29/11/2026). Onglet proposé :
  Library (en suspens : le nom). Panneau « Linked here » retiré. Fichiers de tous types intégrés
  ou liés, visionneuse plein écran, rangés dans l'arborescence de la bibliothèque que le serveur
  reproduit ; lisibles sans Cleis (outil libre `cleis-files` + clé de récupération, copie lisible
  sur l'ordinateur, ou fichiers en clair sur le serveur au choix par espace). En suspens : défaut,
  lecteurs 3D / vidéo, masquage des noms côté serveur.

- **D-133 Onglets : ordre et affichage réglables** (29/11/2026, troisième tour). Ordre par défaut :
  Vault, Calendar, Library, Contacts, Health, Activity, Settings ; Settings › Preferences › Tabs les
  déplace (poignée) et les masque. Activity : admins seulement. Health : affiché pour les admins,
  masqué par défaut pour les membres non admins qui ont un coffre personnel (ils peuvent l'afficher).
- **D-134 Panneaux latéraux redimensionnables et fermables** (29/11/2026), comme Notion et Claude :
  bord à tirer (ligne d'accent pendant le geste, largeur affichée), bouton de panneau dans la barre
  du contenu, Ctrl+\ pour la barre latérale ; largeurs et panneaux ouverts gardés par onglet.
- **D-135 Calendrier, troisième tour** (29/11/2026). Corps des cartes : valeurs retouchées à la main
  par l'utilisateur (#1D1B19 accent, #171B1B sarcelle, #19171D violet), déclinées pour les autres
  couleurs. Cases « People » neutres. Vue Team par équipes repliables, chaque personne en détail
  (cartes) ou résumée (barre d'heures par jour). « Agenda » remplacé par **My Tasks**, à droite de
  Team : tâches du jour à cocher, sous-tâches dans le panneau de droite. Notifications **dans
  l'appli seulement** (cloche avec réponse rapide Yes / Maybe / No / Other time), aucune
  notification système ni fenêtre surgissante. Une tâche donnée à quelqu'un est acceptée par défaut.
- **D-136 Une seule fenêtre pour événement et tâche** (29/11/2026). La case avant le titre montre ce
  que Cleis a compris : heure fixe et autres personnes → événement (invitation dans la cloche) ;
  sinon → tâche (les personnes nommées la reçoivent dans My Tasks). Un clic change. Rappel au
  choix : interrupteur et délai. « + » ajoute membres et contacts ; pas d'invitation par e-mail.
- **D-137 Choix du § 11 tranchés** (29/11/2026) : dans Cleis (pas d'appli sœur) ; pas
  d'invitations externes ; pages collaboratives en direct dès le départ (CRDT) ; nom « Library » ;
  mon calendrier visible des membres par défaut (événements privés cachés).
- **D-138 Bibliothèque, troisième tour** (29/11/2026). Icône de page : emoji ou icône de Cleis.
  Modèles prêts (table de projets, page de projet, planning éditorial, compte rendu, workflow)
  avec un panneau d'options en mots simples (colonnes, choix, vues, contenu des pages). Protection
  choisie à la création d'une page ou d'un dossier : **Readable** (défaut : fichiers ordinaires
  sur le serveur, lisibles sans Cleis) ou **Encrypted** (papiers administratifs, contrats) ;
  Settings › Library files la change par dossier parent. Pas de copie lisible en plus. « Masquer
  les noms sur le serveur » : désactivé par défaut.
- **D-139 Lecteurs de fichiers** (29/11/2026, choix laissé à Claude) : réactifs, sans carte
  graphique dédiée, un outil par type et par système. Images : GPUI. PDF : Pdfium
  (`pdfium-render`, rendu CPU, ~10 Mo) ; `hayro` (pur Rust, CPU) à suivre. Vidéo : lecteur du
  système, décodage matériel du GPU intégré (Media Foundation, `IMFMediaEngine` en mode serveur
  d'images sous Windows ; AVFoundation et l'élément `surface` de GPUI sur Mac). Tableurs : `calamine`
  (lecture seule) affiché comme une table de Cleis ; Word : lecteur de Cleis (texte, titres,
  tableaux, images) ; PowerPoint : aperçu du système (gestionnaire d'aperçu sous Windows, Quick
  Look sur Mac), sinon la vignette du fichier. 3D : **Obview 3D** (Vulkan, repli OpenGL 4.3) :
  fenêtre plein écran = Obview ouvert sur le fichier ; vignette dans la page = une commande
  d'Obview à ajouter (`--thumbnail`, rendu hors écran). HTML : vue web du système dans sa fenêtre,
  scripts coupés. Partout : « Ouvrir avec » en dernier recours.
- **D-140 Health, troisième tour** (29/11/2026). Pas de tâches : « Change » ouvre l'élément dans le
  Vault, mot de passe affiché, générateur flottant dessous (aléatoire, mots, PIN ; longueur ;
  « Use this password ») ; bascule Personal / organisation en tête de Health.

- **D-141 Version 0.3.0** (29/11/2026) : agenda, tâches, réunions, projets, bibliothèque, fichiers
  et les retouches du Vault de cette série (D-128 à D-145) sortent ensemble en 0.3.0. Les maquettes
  du canevas « travail » ont leur propre allure : le code les traduit dans les composants de Cleis
  (`theme.rs`, `ui.rs`), comme les maquettes 54 faites dans `design/maquettes/`.
- **D-142 Vault : espaces et dossiers repliables, icônes emoji** (29/11/2026, maquettes 54a–54c).
  Dans la liste, la ligne d'un espace ou d'un dossier se plie et se déplie comme un groupe de même
  nom (D-123) : fermée, son icône ; au survol, « › » ; ouverte, « ⌄ » ; état gardé. Coffre
  personnel et coffres d'organisation. Icône d'un dossier ou d'un espace : un emoji ou une icône de
  Cleis (menu Icon : Emoji / Cleis icons, Default) ; pas d'image personnelle dans le Vault.
- **D-143 Couleur des cartes au choix, aucune par défaut** (29/11/2026). Champ « Colour » (aucune,
  ou une des couleurs de la charte) sur un événement ou une tâche ; remplace la couleur par
  calendrier de D-130 et D-135 (les valeurs de corps de D-135 restent pour les cartes colorées).
- **D-144 « + New | ▾ » et tâches à plusieurs** (29/11/2026). Le bouton principal devient « + New »
  avec une flèche séparée qui liste ce qu'on peut créer (Calendar : Event, Task, Quick capture) ;
  la fenêtre s'ouvre sur ce type et peut basculer. Remplace la devinette de D-136 : une tâche peut
  avoir plusieurs personnes. Une tâche a un ou plusieurs assignés (soi-même ou d'autres) ; l'auteur
  et les assignés peuvent la modifier.
- **D-145 Team, Library** (29/11/2026). Vue Team : les personnes cochées dans People s'affichent en
  premier, sous « Team », puis les équipes. Modèle « Project Table » (au lieu de « Projects »).
  Clic droit dans la barre latérale de la Library : New page, New Project Table, New folder, From a
  template ›, Upload files…, Change icon…, Rename, Protection ›, Move to trash.

- **D-146 Cinquième tour** (29/11/2026, retouches de l'utilisateur sur le canevas). « + New ▾ » est
  un seul bouton : un clic n'importe où ouvre le menu (Event, Task ; Quick capture retiré du menu,
  il reste sur son raccourci). Fenêtre Task : interrupteur **Create invite** sous Reminder,
  désactivé par défaut (met aussi la tâche dans le calendrier des assignés, en invitation) ;
  mention « can edit » retirée. Vue Team : plus de ligne « Shown » ; un groupe déplié montre les
  cartes de ses membres comme les personnes cochées. Library, clic droit : « New page » crée une
  page vide, son survol ouvre les modèles (Blank page, Project Table, Project page, Meeting
  notes, Social media planning, Workflow, Manage templates…) ; « New Project Table » et « From a
  template » retirés. Les maquettes 54 du Vault restent dans le dépôt, hors du canevas.

- **D-147 Fenêtre Event, validation** (29/11/2026). Plus de choix de calendrier ni de bande des
  disponibilités : l'auteur est toujours concerné, l'événement va dans son calendrier et dans
  celui des personnes choisies. **Create invite** (désactivé par défaut) est sur l'**Event** :
  allumé, les personnes reçoivent une invitation à accepter ; éteint, l'événement est mis dans leur
  calendrier. Une tâche est imposée : jamais d'invitation (corrige D-146). Maquettes validées par
  l'utilisateur ; les réglages par défaut s'ajusteront à l'essai.

- **D-148 Lot 1 de la 0.3.0 : événements et tâches dans le coffre** (29/11/2026).
  - **Stockage.** Deux nouvelles sortes d'enregistrements scellés, `event` et `task`
    (`cleis_core::work`), dans la table `records` comme les éléments et les contacts : même
    scellement (AAD `cleis/{sorte}/{id}/{espace}`), même fusion de synchronisation, mêmes
    suppressions définitives (`purged`). La table des coffres faits avant limitait les sortes par
    un `CHECK` que SQLite ne sait pas retirer : `migrate` la reconstruit une fois, dans une
    transaction, lignes, révisions et colonnes de synchronisation gardées (essai
    `events_and_tasks_in_a_vault_made_before_them`).
    *Pourquoi une seule table plutôt qu'une table à part (qu'une 0.2 ignorerait) :* toute la
    mécanique d'organisation (envoi, réception, rechiffrement, déplacement d'espace) travaille sur
    `records` ; une seconde table la doublait partout et laissait une 0.2 effacer la table de la
    copie synchronisée à chaque passage. *Contrepartie :* un appareil resté en 0.2 qui synchronise
    le même coffre par un dossier ou une place refuse la fusion (contrainte `CHECK`) tant qu'il
    n'est pas mis à jour : **tous les appareils passent en 0.3.0** (dit dans les notes de version).
  - **Dates.** Jours depuis 1970 et minutes après minuit, à l'heure de celui qui lit (« heure
    flottante », comme un `DATE-TIME` `.ics` sans fuseau) : les membres d'une organisation
    partagent un fuseau ; les fuseaux viendront avec les calendriers externes.
  - **Ce lot.** Onglet Calendar (après Vault, interrupteur dans Préférences) : semaine, jour,
    mois, cartes fines, Weekends (le week-end masqué devient une bande ; un samedi ou un dimanche,
    la semaine montrée est la suivante), petit calendrier, « From Cleis » (renouvellements du
    Vault, anniversaires des contacts, une couleur), panneau de droite (prochain événement, tâches
    de la semaine, rappels), My Tasks avec sous-tâches et notes, formulaire Event / Task
    (« + New ▾ », double clic dans un jour, raccourci New ; E et T dans le menu), Paramètres ›
    Calendar (week-ends, durée d'une tâche, calques). Les événements et tâches vont dans le coffre
    personnel ; les personnes choisies sont enregistrées, le partage avec elles (leurs calendriers,
    Team, invitations, cloche) vient au lot 2 avec la synchronisation d'organisation des nouvelles
    sortes (le serveur ne les accepte pas encore : `api.rs` filtre `entry` / `contact`).
  - **Reportés :** déplacer une carte à la souris, menus du clic droit, événements sur plusieurs
    jours depuis le formulaire (le modèle les connaît), rappels affichés à l'heure (la cloche, lot 2).

- **D-149 Lot 2 : le calendrier avec l'organisation, retouches du lot 1** (29/11/2026).
  - **Retouches demandées sur le premier build** : poignées sur les bords d'une carte (glissées
    sur un autre jour, la carte couvre plusieurs jours ; la carte elle-même se déplace) ; une carte
    sur plusieurs jours est une barre au-dessus des colonnes (semaine, chaque semaine du mois) ;
    clic ailleurs qui ferme « + New ▾ » ; clic droit sur une carte (Open, Mark as done, Private,
    Delete) ; vue Grid / Team / My Tasks gardée, My Tasks avec sa propre période ; réglage
    « Default duration of a task » retiré ; heures et durées en deux cases qui tournent comme un
    minuteur (molette, flèches au survol, ↑ ↓, chiffres ; minutes de 5 en 5 ; changer le début
    déplace la fin) ; plus de date dans la barre pour un jour (sa colonne ou sa liste la donne).
    Une tâche a maintenant un dernier jour (`Task::end_day`).
  - **Calendrier de l'organisation** : un espace par organisation (`SpaceInfo::calendar`),
    fait par un admin à la première ouverture de l'onglet Calendar (ou au premier événement
    partagé), donné à chaque membre et à chaque invité comme « Uncategorized » ; jamais listé
    dans le Vault (`take_calendars`). Un événement avec des membres ou l'équipe, une tâche
    donnée à un membre y vont ; sinon le coffre personnel. Passer de l'un à l'autre fait un
    nouvel enregistrement et efface l'ancien (aucune copie ne reste d'un côté).
    *Pourquoi un espace partagé plutôt qu'une copie par participant (conception § 5.1) :* les
    droits, le rechiffrement, la synchronisation existent déjà pour un espace ; D-131 dit que la
    visibilité entre membres est une règle d'affichage, pas un secret (un sujet confidentiel va
    dans un espace restreint).
  - **Qui voit quoi** : mon calendrier montre mes événements personnels, ceux dont je suis
    l'auteur ou une des personnes, les tâches que je fais (celles que je donne vont chez les
    assignés, D-131), le calendrier Team si coché, et ce qui concerne les personnes cochées sous
    People ou les membres des groupes cochés.
  - **Nouvelles sortes** : `reply` (réponse d'un membre, son propre enregistrement : aucune
    réponse perdue à la fusion), `group` (groupes de l'organisation, faits par « Save what is
    shown as a group »), `mirror` (mon calendrier personnel publié pour les membres, selon
    « My calendar on other screens » : Members, Busy times only, Nobody ; événements privés
    toujours exclus ; recalculé par l'appli, six semaines en arrière, douze en avant). Liste
    commune au serveur et à l'appli : `cleis_core::RECORD_KINDS`. **Un serveur d'organisation
    doit passer en 0.3.0** : un serveur 0.2 refuse ces sortes (l'appli les garde, elles ne
    partent pas).
  - **Vue Team** (maquette Cal-Team) : ligne Team (tout le monde), moi, les personnes de People,
    puis les groupes repliables ; heures prévues et barre de charge (7 h par jour ouvré) ; l'œil
    affiche la personne dans la grille.
  - **Cloche** (D-137, maquette Notifications) : invitations (Yes, Maybe, No, Other time avec jour
    et heure proposés et un mot), réponses reçues (« Take this time » déplace l'événement),
    ce que d'autres m'ont ajouté, rappels dus (Open, In 5 min) ; « Mark all read », retirer une
    ligne ; jamais de fenêtre ni de notification du système. Compteur sur la cloche.
  - **Reportés** : invitations aux contacts hors de Cleis (iMIP), créneaux libres dans la fenêtre
    Event, calendriers Outlook / Teams (En suspens 17).

- **D-150 Retouches sur le build du lot 2** (29/11/2026).
  - **My Tasks** n'est plus une vue : une ligne en haut de la barre latérale (le nombre des
    tâches du jour et en retard) ouvre une fenêtre de côté plus large (520 px) à la place du
    panneau ; sa propre période Day / Week / Month (la semaine est celle de la grille) ; une
    tâche ouverte prend la place de la liste, flèche de retour. Une vue « tasks » enregistrée
    avant devient cette fenêtre ouverte.
  - **Glisser** : la carte elle-même s'allonge, se raccourcit ou se déplace pendant le
    glissement (aperçu calculé à chaque jour survolé), plus de rectangle qui suit le pointeur.
  - **Clic droit dans un jour**, à côté des cartes : New event, New task ce jour-là.
  - **Plus aucune date dans la barre** (la colonne, le petit calendrier la donnent).
  - **Ctrl+Z** (⌘Z) dans l'onglet Calendar : chaque changement (création, modification,
    suppression, glisser, fait / pas fait, sous-tâche, privé, horaire accepté) est annulé dans
    l'ordre inverse, cent au plus ; un enregistrement réécrit après un effacement n'est plus
    effacé (`Vault::put` retire sa ligne de `purged`).
  - **Minuteurs** : un cran de molette = un pas (Windows envoie trois lignes par cran) ; une
    durée va jusqu'à 24 h.
  - **« from Hugo » retiré** des cartes et de My Tasks ; la cloche dit toujours qui a ajouté.


- **D-151 Lot 3 de la 0.3.0 : la Library ; retouches du calendrier** (29/11/2026).
  - **Pages en CRDT** (D-137) : chaque page, dossier ou table est un document Loro (MIT,
    `cleis_core::library::PageDoc`) : titre, icône, parent, ordre, corbeille, blocs (texte, titres,
    listes, cases, blocs repliables, citations, encadrés, code, séparateurs, onglets, vue d'une
    table, lien, tâches de la page, pages dessous) ; pour une table ses champs et ses vues, pour une
    ligne ses valeurs (une valeur JSON par champ : fusion champ par champ). Sorte d'enregistrement
    `page` (instantané scellé, historique compris) ; `RECORD_KINDS` l'accepte, le serveur aussi.
    Pourquoi : deux personnes qui écrivent dans la même page ne perdent rien (§ 7.2) ; Loro est en
    Rust, MIT, avec texte, listes déplaçables et annulation. Contrepartie : l'instantané grossit
    avec l'historique (à compacter plus tard si besoin).
  - **Fusion** : la synchronisation garde toujours la copie changée en dernier ; pour une `page`,
    la copie écartée est mise de côté scellée (table `merges`, par `sync_with` et `org_apply`)
    puis fusionnée par l'appli (`library::reload`, `take_merges`) et renvoyée si l'autre copie n'a
    pas tout. Essais : `pages_edited_on_two_devices_merge` (store), fin de
    `calendar_shared_with_member` (deux membres, vrai serveur).
  - **Édition** : un bloc à la fois dans une boîte (`TextareaState`), les autres dessinés avec
    leurs marques (`**gras**`, `*italique*`, `~~barré~~`, `` `code` ``, liens ; `cleis_core::inline`) ;
    clic au bon caractère, Entrée coupe le bloc, Retour arrière au début le joint, ↑ ↓ passent
    d'un bloc à l'autre, Tab / Maj+Tab entrent ou sortent d'un bloc repliable, Ctrl+B / I / E,
    raccourcis Markdown (`# `, `- `, `[] `, `> `, ```` ``` ````, `---`), menu « / » filtré au
    clavier, poignée (menu : Transformer en, Couleur, Dupliquer, Mettre dans le calendrier,
    Monter / Descendre, Supprimer ; glisser pour déplacer), Ctrl+Z / Ctrl+Maj+Z (annulation de
    Loro, propre à l'appareil).
  - **Arbre** : une section par espace (ceux de l'organisation, puis le coffre personnel
    « Private »), Favoris en tête, Modèles et Corbeille en bas ; plier, glisser une page dans une
    autre, renommer (double clic, F2), recherche. Clic droit (D-145, D-146) : New page ▸ modèles,
    New folder, favori, icône, renommer, dupliquer, enregistrer comme modèle, corbeille ;
    « Upload files » et « Protection » viendront avec les fichiers (lot 4).
  - **Modèles** : Blank page, Project Table et Social media planning (options : colonnes, vues,
    ce que contient chaque page de ligne), Project page, Meeting notes, Workflow ; modèles faits
    par l'équipe (Save as template) ; une page vide propose les modèles. Les noms écrits par un
    modèle sont dans la langue de l'utilisateur.
  - **Tables** : vues Table (groupée par personne ou par choix), Cartes (par statut, glisser une
    carte change sa valeur), Calendrier (le mois par date, glisser change la date) ; valeurs
    éditées sur place (texte, nombre, montant, date, choix avec création d'option, personnes,
    contact, case, lien, formule, tâches faites) ; filtres, recherche, tri, colonnes masquées,
    largeur tirée, verrou des colonnes et des vues ; « No. » suivant ; page de ligne avec ses
    valeurs en haut (maquette Lib-Project). Les tâches d'une page sont de vraies tâches du
    calendrier (`Task::page`), dans le calendrier de l'organisation pour une page d'organisation.
  - **Icônes** : emoji (liste choisie, mots anglais et français, récents) ou icônes de Cleis.
  - **Calendrier (retours sur le build D-150)** : My Tasks sous le petit calendrier ; dans la
    fenêtre My Tasks, une tâche cliquée élargit la fenêtre et montre ses sous-tâches dans un second
    volet, la liste restant visible ; un clic gauche sur une carte (ou une ligne du panneau) montre
    l'événement ou la tâche à droite (maquettes Cal-Meeting, Lib-Task : personnes et réponses,
    heures, répétition, rappel, projet, ajoutée par, sous-tâches) ; l'édition seulement par clic
    droit › Edit.
  - En suspens : commentaires et historique d'une page (maquette Lib-Task) ; mentions « @ » dans
    le texte ; fichiers, protection par dossier (lot 4).

- **D-152 Retouches de la Library et du calendrier ; imports Bitwarden JSON et Notion**
  (30/11/2026).
  - **Sections de la Library** : plus de section par coffre. Une section par organisation (son
    espace de calendrier, D-149, créé par un admin à l'ouverture de la Library, nommé comme
    l'organisation), puis **Private** (l'espace personnel), toujours montrée ; un autre espace
    n'apparaît que s'il porte déjà des pages. Pourquoi : l'utilisateur ne veut que les sections
    qu'il a décidées, pas le reflet du Vault.
  - **Sous-menu du clic droit** (New page › modèles) : il se fermait dès que le pointeur passait
    sur une ligne voisine en chemin ; il reste maintenant 220 ms (« intention » de survol, comme
    les menus de macOS et Windows) et tant que le pointeur est dessus ; ses lignes ne le
    referment pas.
  - **My Tasks** dans la barre du calendrier : ligne de 44 px encadrée, texte grand et gras,
    icône de 20 px, nombre en pastille : la catégorie se distingue des calques.
  - **Animations** (160 ms, `ui::MOVE_MS`) : largeur et place des cartes de plusieurs jours, largeur
    de la fenêtre My Tasks quand le volet des sous-tâches s'ouvre, fiche de droite et panneau des
    options (`panel_in`), vues du calendrier et pages (`page_in`), dialogues et menus flottants
    de la Library (`menu_in`). `ui::Moves` garde la dernière place de chaque élément animé.
  - **Fiche d'un événement** : la phrase « Right-click the card to edit it » retirée (pas de texte
    d'explication visible).
  - **Import JSON de Bitwarden** (`cleis_core::import_json`) : l'export non chiffré (`folders`,
    `items` : identifiants, notes, cartes, identités, clés SSH, champs personnalisés, plusieurs
    adresses) passe par l'aperçu et les colonnes de l'import CSV (`import_csv::preview_of`) ; un
    export chiffré (`"encrypted": true`) est refusé avec son message. Pourquoi l'aperçu commun :
    mêmes réglages de colonnes, mêmes doublons, même essai.
  - **Import Notion** (`cleis_core::import_notion`, clic droit de la Library › Import from
    Notion…) : l'export « Markdown & CSV » (zip, zips imbriqués de Notion, dossier dézippé ou
    fichiers) ; une page `.md` devient une page avec ses blocs (titres, listes, cases, blocs
    repliables, citations, encadrés `<aside>`, code, séparateurs ; un tableau Markdown reste en
    bloc de code), ses sous-pages sous elle ; une base `.csv` (`_all.csv` de préférence) devient
    une table, colonnes typées d'après leurs valeurs (case, lien, nombre, date, choix, texte
    long, texte), chaque ligne une page avec son contenu, sans répéter ses propriétés. Les liens
    entre pages Notion deviennent leur texte ; les images et fichiers joints ne sont pas repris
    (lot 4). Lecture des fichiers en tâche de fond.
  - En suspens : images et fichiers de l'export Notion (avec les fichiers du lot 4) ; choix
    multiples de Notion (`A, B`) gardés en texte.

- **D-153 Library : texte rendu pendant la saisie, tableaux, glisser ; My Tasks dans le panneau**
  (30/11/2026, retours de l'utilisateur sur le build 775f7a7).
  - **Texte rendu en saisie** : la boîte d'un bloc tient le texte tel qu'il s'affiche, ses styles
    à côté (`cleis_core::inline::Rich`, décorations de `TextareaState`) ; plus aucune marque
    Markdown visible. Le texte enregistré garde les marques (`**`, `*`, `~~`, `` ` ``, liens,
    `<u>`, `<c:couleur>`, `<bg:couleur>`) ; quand une écriture serait ambiguë, `Rich::to_source`
    passe aux balises `<b>`, `<i>`, `<s>`, `<code>` et aux échappements `\`, vérifié par une
    relecture (essai aléatoire de 300 × 5 textes, 30 000 sans échec en local). Taper `**gras**`,
    `*it*`, `_it_`, `~barré~`, `` `code` `` applique le style à la fermeture, comme Notion ; la
    frappe après un gras continue en gras (pas après un code ni un lien). Pourquoi pas un éditeur
    maison : la boîte de GPUI garde IME, sélection, annulation ; seules les décorations changent.
    Le titre en saisie garde sa taille (le `Textarea` reçoit taille, interligne, graisse).
  - **Barre sur une sélection** (Notion) : Turn into, lien (Ctrl+K), gras, italique, souligné,
    barré, code, couleur du texte et du fond (9 teintes de Notion, gardées lisibles par
    `fit_contrast`). Ctrl+B/I/U/E, Ctrl+Maj+S ; sans sélection, le style s'applique à la suite.
    Italiques de Geist ajoutées (même version npm).
  - **Tableau simple** (`BlockKind::Grid` → `Row` → cellules texte, ligne d'en-tête) : « / » ›
    Table en crée un de 3 × 3 ; Tab / Maj+Tab, Entrée (ligne suivante, créée au besoin), ↑ ↓ ;
    « + » à droite et en bas ; clic droit sur une cellule : insérer, supprimer ligne ou colonne,
    en-tête, supprimer le tableau. Les tableaux Markdown importés (Notion) en deviennent un. Le
    Ctrl+C de blocs écrit du Markdown (`blocks_markdown`).
  - **Project table** n'est plus un modèle de page : « / » › Project table ouvre ses options, crée
    la table sous la page et l'affiche dedans (bloc `TableView`) ; « Linked table » montre une
    table existante.
  - **Clic droit › New page** (et Blank page) crée une page vierge tout de suite, son titre à
    taper ; les autres modèles gardent le dialogue.
  - **Retour arrière** (boutons de la souris, Alt+←) : la page de la Library ouverte fait partie de
    la vue mémorisée.
  - **Menu « / »** : les flèches tournent et la liste suit la ligne choisie.
  - **« + » et poignée** : la ligne s'étend dans la marge (le survol ne se perd plus en allant
    vers eux), centrés sur la première ligne de texte quel que soit le bloc.
  - **Clic droit** sur un bloc (en saisie aussi) : son menu ; sur l'en-tête d'une colonne de table :
    le menu du champ.
  - **Emoji** : tous ceux que Windows 11 dessine (Emoji 16.0, sans drapeaux), dans les catégories
    de son panneau (Smileys et animaux, Personnes, Fêtes et objets, Nourriture et plantes,
    Transports et lieux, Symboles — cœurs compris), teint au choix, recherche en anglais et en
    français (CLDR, `emoji_words.rs` par `design/tools/emoji_words.py`), liste virtuelle.
    Crate `emojis` 0.9.1 (MIT/Apache, données Unicode).
  - **Glisser** dans la barre latérale : au-dessus, dans ou sous une page (repère tracé) ; une page
    glissée dans une autre y fait un lien.
  - **Ctrl+A** : dans un bloc, son texte ; une seconde fois (ou hors saisie), tous les blocs ;
    Suppr, Ctrl+C, Ctrl+X agissent sur eux, Ctrl+Z les rend.
  - **Calendrier** : le bouton My Tasks de la barre latérale est retiré ; le panneau de droite
    (Today) porte My Tasks avec ses périodes Day / Week / Month et sa liste groupée ; une tâche
    cliquée élargit le panneau (animé), ses sous-tâches à côté. Un clic sur une carte montre
    toujours sa fiche à la place du panneau.
  - En suspens : largeur réglable des colonnes d'un tableau simple ; images des exports Notion
    (lot 4) ; collage de Markdown en blocs.

- **D-154 Library comme le Vault, aperçus du glisser, tableaux réglables, tâches placées**
  (30/11/2026, retours sur le build 4a5ec72).
  - **Barre latérale** de la Library dessinée comme celle du Vault : sections (icône, nom,
    nombre de pages, « + »), lignes de 28 px, Import et Trash en bas ; le bouton Templates est
    retiré (Manage templates… reste dans New page ›). Clic droit sur Trash : Ouvrir, Vider la
    corbeille (confirmé). Import : export Notion, Markdown, CSV.
  - **Replier une section** (Vault : My vault, chaque organisation ; Library : chaque section,
    Favoris) : au survol, son icône devient la flèche des groupes de mots de passe (« Click to
    fold ») ; état gardé dans `Preferences::folded_sections`.
  - **Poignée d'un bloc** : centrée sur sa première ligne pour chaque sorte de bloc (marges de
    l'encadré, du code, du tableau, des blocs Tasks / Notes / vue de table) ; clic gauche :
    glisser seulement ; clic droit : le menu.
  - **Glisser** : l'élément suit le pointeur tel qu'il est (bloc : `BlockGhost` ; carte du
    calendrier : sa carte) et sa place d'arrivée est dessinée (bloc et page de la barre latérale :
    sa copie en pointillé au-dessus ou au-dessous ; carte : déjà montrée au jour visé) ; l'original
    reste pâle à sa place.
  - **Modèles** : clic droit › New page › un modèle le crée tout de suite, avec ses options
    habituelles, sans dialogue ni réglages ; « / » › Project table aussi. Le modèle Project page
    contient un tableau de projets (créé sous la page, montré dedans : `make_missing_tables`).
  - **Tables** : traits entre les colonnes, en-tête sur fond ; tables plus larges que la page :
    défilement horizontal avec sa barre (`scroll::hbar`), dans la page comme sur la page de la
    table ; largeur des colonnes réglable aussi dans une page. Réglages (roue) : un champ s'ouvre
    pour être renommé, ses étiquettes ajoutées, renommées, supprimées, colorées (7 teintes), la
    colonne supprimée. Client : un nom tapé qui n'est pas un contact (une marque) est gardé
    (`Cell::Text` dans un champ Contact).
  - **Tableau simple** : largeur des colonnes réglable en tirant leur bord (gardée dans le
    `view` du bloc, 180 px par défaut), défilement horizontal.
  - **Menu « / »** : un clic ailleurs le ferme. **Clic droit dans une page** (hors des blocs) :
    le menu de la page (New page, Import…). **Glisser des fichiers ou dossiers** depuis
    l'ordinateur sur la barre latérale ou une page : importés (Notion, Markdown, CSV ; les autres
    fichiers viendront avec le lot 4).
  - **Tâches depuis la Library** : le « + » du bloc Tasks et « Add to the calendar » d'une case
    ouvrent le formulaire Task du calendrier, qui exige le jour et la durée (`require_when`) pour
    la placer ; la tâche appartient à la page (et va au calendrier de l'organisation pour une page
    d'organisation). Le bouton lien du bloc Tasks cherche une tâche existante du calendrier et la
    rattache à la page. Toute création depuis la Library vers le calendrier suit cette règle.
  - En suspens : fichiers et lecteurs (lot 4).

- **D-155 Library : interactions de Notion (sélection, mentions, liens), vues ordonnées**
  (30/11/2026, retours sur le build 16e866b ; comparé aux interactions de Notion).
  - **Texte en saisie à sa place** : la boîte de saisie d'un bloc est la plus petite de
    gpui-component (`Size::XSmall` : 4 px de chaque côté, rien au-dessus) tirée de 4 px de chaque
    côté (`EDIT_INSET`) ; le texte, la poignée et le « + » ne bougent plus quand on clique.
  - **« + » de la marge** (comme Notion) : une ligne vide dessous (Alt : dessus), « / » tapé
    dedans, le menu ouvert ; une ligne vide survolée est reprise. Le « / » part si le menu se ferme
    sans choix (Échap, clic ailleurs, autre bloc) : `Slash::plus`, `close_slash`.
  - **Clic dans le vide** d'une page : fin de la saisie et de la sélection de blocs (la page
    reçoit le clic ; ce qui est cliqué dans un bloc l'arrête). Clic sur un autre bloc : sa saisie.
  - **Sélection de blocs** (`blocks_selected` : liste d'ids) : clic sur une poignée = ce bloc ;
    Maj+clic = de la poignée cliquée avant jusqu'à celle-ci ; Ctrl (Cmd)+clic = ajouté ou ôté ;
    Ctrl+A deux fois = tous ; Échap en saisie = le bloc sélectionné. Sur la sélection : glisser
    une de ses poignées les déplace tous dans leur ordre (aperçu de tous sous le pointeur et à
    l'arrivée), Suppr, Ctrl+C / X, Ctrl+D (copies après elles), Ctrl+Maj+↑/↓ (déplacées), ↑/↓
    (bloc voisin ; Maj : la sélection s'étend), Entrée (saisie). Le menu d'une poignée agit sur
    toute la sélection quand le bloc en fait partie. En saisie : Ctrl+D, Ctrl+Maj+↑/↓ sur le bloc.
  - **Ctrl+Z** : chaque action sur les blocs (déplacer, copier, supprimer, coller, mention…) est
    un pas à elle ; seule la frappe se groupe (900 ms) — `lib_change` (pas) / `lib_type`
    (frappe), groupes du gestionnaire d'annulation de Loro (`UndoKeeper::begin` / `end`).
  - **Liens** : une adresse collée sur du texte sélectionné en fait un lien ; la boîte de lien
    de la barre s'applique à chaque lettre (Entrée ferme, Échap revient au texte) ; au survol
    d'un lien, la main et l'adresse en info-bulle ; clic : ouvert. Les touches de la boîte de lien
    ne vont plus au bloc (`box_focused`).
  - **Lignes collées** : la première rejoint le texte au curseur, les suivantes deviennent des
    blocs (Markdown lu : listes, titres, cases, citations, code, tableaux), la fin du texte vient
    après (`import_notion::pasted_blocks`). Pas dans le code ni dans une case de tableau.
  - **Mentions « @ »** (comme Notion) : « @ » en début de mot ouvre la liste People, Pages and
    projects, Tasks, Passwords, filtrée par ce qui suit ; le choix devient le nom lié
    (`cleis:contact:…`, `cleis:page:…`, `cleis:task:…`, `cleis:entry:…`, `Target::Entry`), en
    couleur d'accent sans soulignement ; un clic ouvre le contact, la page, la tâche ou l'élément
    du Vault. Une page d'organisation ne nomme que les éléments du coffre de cette organisation
    (aucun nom privé dans une page partagée) ; seul le nom est écrit, jamais un secret.
  - **Vues d'une table** : leurs onglets se réordonnent en les glissant (repère d'insertion,
    `ViewDrag`, `move_view`).
  - **Survol des tables** : la ligne à 40 % de l'intensité d'avant, la case à 100 % avec ses
    bords éclaircis : les traits de séparation et la case survolée restent distincts.
  - En suspens : fichiers et lecteurs (lot 4).

- **D-156 Petits écrans, Team visible, mentions enrichies, Health, transitions** (30/11/2026,
  retours sur la 0.3.0 en brouillon).
  - **Calendrier sur un petit écran** : Grid · Team dans son propre cadre à droite de
    Day · Week · Month, toujours affiché (sans organisation, Team montre l'utilisateur et les
    personnes cochées) ; la barre passe sur deux lignes au lieu d'être coupée, Weekends garde son
    seul interrupteur quand la place manque. Le panneau de droite (Today, My Tasks, détail) se pose
    **sur** les jours, sous leur barre, quand jours et panneau ne tiennent pas côte à côte (jours
    au moins 560 px) ; la barre latérale du calendrier s'efface d'abord d'elle-même et revient
    quand la fenêtre s'élargit (`agenda::fit`). En-tête de My Tasks : titre, puis Day · Week ·
    Month sur sa propre ligne. Barre du haut : le nom s'efface (coupé) avant les boutons de la
    fenêtre ; « + Nouveau … » devient « + » (info-bulle) sous 1 280 px. `--size LxH` pour les
    captures (`SIZE=1100x680` dans `appshots.sh`). Les colonnes du Vault gardent la règle de la
    0.2.4 (rétrécies en proportion).
  - **Mentions** : survoler une mention montre sa fiche (`MentionCard` : contact — poste,
    société, e-mail, téléphone, étiquettes ; page ou projet — dossier, valeurs du projet, date ;
    tâche — jour, durée, projet, sous-tâches ; élément du Vault — dossier, identifiant, site,
    jamais de secret) ; un clic l'ouvre. **« # »** après un mot liste les projets (lignes des
    tables de projets) et en fait un lien ; « # » en début de ligne reste le raccourci de titre.
  - **Projet d'un événement ou d'une tâche** : ligne Project du formulaire, choisi parmi les mêmes
    projets (recherche, Entrée prend le premier, None) ; `Event::page` ajouté ; le détail d'un
    événement montre son projet.
  - **Onglets** : Library désactivable dans Settings › Preferences comme Calendar ; **Health
    masqué par défaut** (une préférence déjà enregistrée est gardée).
  - **Health** : « Change » ouvre l'élément dans le Vault, le nouveau mot de passe proposé sous
    sa case (Apply / Cancel, D-140) ; colonne **Password** masquée, un œil par ligne et un dans
    l'en-tête pour voir quel mot de passe est répété ; masquée de nouveau en quittant Health.
  - **Transitions** : tout menu ou carte flottante apparaît en fondu avec une légère descente
    (`drop_in`, y compris les menus des listes et les calendriers des dates) ; les cartes du
    calendrier changées de jour, les blocs d'une page déplacés, les cartes d'un tableau et les
    pages de la barre latérale **glissent** de leur ancienne place à la nouvelle (`ui::Flip` :
    seul un changement de place logique glisse, pas un défilement), sans mouvement quand le
    système le demande.

- **D-157 Fichiers de la Library, lecteurs, protection (lot 4)** (30/11/2026, maquettes Lib-Files,
  Lib-Viewer, Settings-Files ; D-138, D-139).
  - **Stockage** : un fichier est un nœud `NodeKind::File` de l'arbre (nom, taille, extension,
    SHA-256, nombre de morceaux) ; son contenu en morceaux de 4 Mio, sorte d'enregistrement
    `blob`, id `<fichier>.<n>`, chacun scellé AES-256-GCM avec la clé de son espace, AAD
    `blob/<fichier>.<n>/<espace>` (`BlobKey`, envoyable à un fil de fond). Pourquoi des morceaux :
    téléversement et lecture en flux sans tout garder en mémoire, envoi au serveur par lots de
    16 Mio au plus (`org_dirty`, `again`), reprise morceau par morceau. Contenu vérifié par le
    SHA-256 à chaque lecture (« fichier abîmé » sinon) ; corbeille vidée : morceaux purgés.
  - **Téléversement** : bouton Upload, clic droit › Upload files…, dépôt sur un dossier ou une
    page, « / » › File ; dossiers recréés tels quels (fichiers cachés laissés), lecture et
    scellement en fond, progression en bas de la barre latérale. Un fichier déposé sur une page
    y devient un bloc `File` (aperçu ou ligne, « Show as a line »).
  - **Lecteurs** (choix de D-139 revus) : images par GPUI ; PDF par **hayro** (pur Rust, rendu
    processeur, polices standard intégrées) plutôt que Pdfium (bibliothèque native de ~10 Mo à
    livrer par système) ; tableurs par **calamine** (xlsx, xls, ods) et CSV ; Word (.docx) lu par
    Cleis (titres, paragraphes, tableaux) ; texte. Déchiffrement, contrôle et rendu en fond.
    Vidéo, son, présentations, HTML : application du système (« Open with… ») ; 3D : Obview 3D
    s'il est installé. La copie confiée au système va dans un dossier temporaire propre au
    processus, effacé au verrouillage, en quittant, et au lancement suivant après un arrêt brutal.
  - **Synchronisation** : envoi limité à 16 Mio de morceaux par requête ; réponse de `/v1/pull`
    bornée à `PULL_BYTES` (24 Mio, au moins une ligne) : le flux reprend à son numéro, un espace
    demandé entier à son curseur (`full_after`, `full_rest`) ; l'appli s'arrête à 72 Mio par
    synchronisation et reprend aussitôt (`more`) ; les espaces demandés entiers restent demandés
    tant que le serveur n'a pas répondu (avant : perdus sur une erreur). Un serveur 0.3.0 refuse
    la sorte `blob` : serveur à passer en 0.3.1.
  - **Protection** : Readable / Encrypted par dossier ou page (clic droit › Protection, Settings ›
    Library files), héritée en dessous ; défaut des nouveaux dossiers de premier niveau dans les
    préférences (`encrypt_new`, Readable par défaut, D-138).
  - En suspens : la copie **lisible** sur le serveur d'organisation (fichiers ordinaires ouverts
    sans Cleis) n'est pas faite : aujourd'hui tout fichier est chiffré de bout en bout, quelle que
    soit sa protection ; à décider avec l'utilisateur : partage réseau du serveur (SMB / WebDAV)
    ou dossier miroir sur le NAS, droits d'accès, ce qui se passe quand on passe de Readable à
    Encrypted. Vignette 3D par Obview (`--thumbnail`), lecteur vidéo intégré (Media Foundation /
    AVFoundation), aperçu PowerPoint : non faits.

- **D-158 Retours du 30/11 : fichiers, tables, calendrier, contacts** (30/11/2026).
  - **Fichiers d'une page** : un fichier n'a de place dans une page que par son bloc. Bloc
    supprimé → fichier à la corbeille (morceaux purgés en la vidant), revenu avec son bloc
    (Ctrl+Z, restauration : bloc remis en fin de page) ; un bloc copié dans une autre page le
    garde vivant (`library::files_follow`, appelé après chaque changement d'une page, Ctrl+Z et
    à l'ouverture). Le lecteur ne montre que les fichiers d'une page par l'ordre de ses blocs.
  - **Téléversement** : fichiers par défaut, dossier à part (« Upload a folder… », bouton dossier) :
    le sélecteur de Windows prend des fichiers ou des dossiers, jamais les deux (vérifié dans
    `gpui-fast-windows` : `FOS_PICKFOLDERS`). Dépôt depuis l'ordinateur : au-dessus ou au-dessous
    du bloc sous le pointeur (trait d'insertion). Image d'une page : largeur réglée par son bord
    droit, gardée dans le bloc (`view = "w:<px>"`).
  - **Pages et dossiers faits depuis une page** : « /page », « /folder » (nom demandé, lien à la
    place du « / ») ; faits par le clic droit de l'arbre : lien en fin de page (sauf page qui liste
    déjà ses pages). Supprimer le lien ne supprime pas la page (choix prudent, différent de Notion).
  - **Tables** : le titre d'une ligne est une valeur tapée sur place ; sa page s'ouvre par le
    bouton « Page / Open » au survol (icône de page dès qu'elle a un contenu). Tab / Maj+Tab : case
    suivante ou précédente, puis ligne suivante (actions `IndentInline` / `OutdentInline` de la
    boîte, prises avant elle) ; sélecteur de date : date tapée (Entrée). Menu du « + » : il
    débordait à droite (un `menu_box` est `absolute`, mesuré 0 px par `popup_below` : `.relative()`) ;
    la table glisse jusqu'à la colonne ajoutée. Panneau Columns : fermé par un clic ailleurs,
    arrêts alignés. Survol des cases : un id (GPUI ne suit le survol que d'un élément identifié).
  - **Calendrier** : From Cleis réglé dans Paramètres (une couche éteinte quitte la liste et la
    grille : `CalendarPrefs::off`) ; tables de la Library à dates (projets, Social media planning)
    en couches cochables (`tables`), leurs lignes ouvrent leur page ; From Cleis tout en haut
    (au-dessus des cartes sur plusieurs jours, semaine et mois) ; carte affichée à droite cerclée
    de sa couleur (blanc sans couleur). Cadenas à gauche, près de l'icône de l'appli.
  - **Contacts** : dossiers renommés et supprimés (contacts rendus à My contacts), contacts
    glissés sur un dossier ou sur My contacts.
  - **Synchronisation personnelle** : vérifié, aucun contenu d'organisation (mots de passe,
    calendrier, Library, contacts, fichiers) dans les copies Google / Microsoft / GitHub / SFTP
    (`Vault::copy_to`, `sync_with`) ; seuls les réglages d'adhésion (adresse, connexion) y sont.
  - En suspens : lecteur vidéo dans une page. Dossier médias et types de contact : D-159.

- **D-159 Maquettes en code réel : dossiers médias, types de contact, cases des tables**
  (30/11/2026). À la demande de l'utilisateur (« les maquettes HTML sont trop loin du résultat
  réel »), les maquettes du 30/11 sont faites dans l'appli même, derrière des options de démo, et
  soumises à validation sur les captures (1440 × 900) avant d'être déclarées finies.
  - **Dossier médias** (`Meta::media`, `Meta::as_list`) : un dossier de fichiers seulement, vu
    comme un navigateur de fichiers (ses dossiers médias d'abord, en vignettes qui montrent leurs
    premières images, puis ses fichiers ; Grid / List gardé par le dossier). Dans une page :
    bloc `BlockKind::Folder` déplié (défilement, aperçu dans le lecteur, sous-dossiers parcourus
    sur place avec un chemin, dépôt de fichiers dans le dossier montré) ou en lien qui ouvre sa
    page (clic droit › Show as a link). « / » › Media folder ; un dossier fait dans un dossier
    médias en est un aussi. Démo : `--lib media|media-sub|media-folder`.
  - **Collection** : l'ancien « Folder » de la Library (pages, tables, dossiers) s'appelle
    Collection dans l'interface (le type interne reste `NodeKind::Folder`). « Group », proposé
    par l'utilisateur, aurait doublé « Groups » (groupes de personnes du calendrier, D-149).
  - **Types de contact** (`cleis_core::contact_type`, `Contact::ctype`, réglage `contact_types`
    du coffre) : nom, icône, champs (colonnes personnalisées des contacts, partagées entre types :
    « Languages » est le même champ pour l'acteur et le comédien de doublage). Modèles : Actor,
    Voice actor, Crew, Company (champs de départ, suggestions de « Add a field »). Une colonne
    personnalisée faite avant les types (VAT number) reste un champ de tous les contacts. Barre
    « Type » en bas de la fiche (Default, types, nouveau type d'après un modèle ou vierge),
    section du type avec « Add a field » (suggérés, champs d'autres types, nouveau champ de tout
    genre), « Types » dans la barre latérale (la liste d'un type montre ses champs en colonnes).
    Les types rejoignent les étiquettes sans les remplacer : Client, Supplier restent des
    étiquettes. Démo : `--menu contact-types|contact-type|contact-field`.
  - **Tables de la Library** : case à gauche de chaque ligne (au survol, toujours dès qu'une
    ligne est cochée), Maj pour une plage, case de l'en-tête pour toutes ; barre « N selected »
    (Duplicate, Delete, ✕). Démo : `--lib select-rows`.
  - **Calendrier** : un clic dans le vide d'un jour ferme la carte affichée.
  - En suspens : validation des captures ; partage des types avec l'organisation (aujourd'hui
    propres au coffre, comme les colonnes des contacts) ; renommer / supprimer un type (clic
    droit dans la barre latérale) ; déplacer des vignettes d'un dossier médias à l'autre en les
    glissant ; durée d'une vidéo sur sa vignette.

- **D-160 Retours du 30/11 au soir : types par section, corbeille des contacts, panneaux, sélecteur
  d'heure, animations** (30/11/2026). Codés sans maquette, à la demande de l'utilisateur.
  - **Image disque Mac** : variante B validée (« Ouvrez Cleis une fois, puis autorisez-le dans
    Privacy & Security ici ») ; fond régénéré (`dmg_background.py`). Le raccourci
    `com.apple.preference.security` ouvre toujours Privacy & Security (forums Apple, macOS 27.3).
  - **Library** : maquettes validées (dossier médias, Collection, cases des lignes).
  - **Types de contact** : rattachés à la section où ils sont faits (`ContactType::owner` : My
    contacts ou une organisation), listés sous ses dossiers, sans icône ; le « + » d'une section
    propose New folder ou New type… ; le dialogue New type demande le nom, un modèle (Blank,
    Actor, Voice actor, Crew, Company) et les champs (nom et genre, Entrée ajoute une ligne). La
    barre Type d'une fiche ne propose que les types de sa section.
  - **Email** : le bouton ouvrait le navigateur parce que Windows confie les liens `mailto:` au
    programme choisi dans Applications par défaut › MAILTO (souvent un navigateur). Cleis lit ce
    choix (`UserChoiceLatest`, puis `UserChoice`, registre de l'utilisateur) : un navigateur →
    l'adresse est copiée, avec un message qui dit où choisir une appli de messagerie.
  - **Photo** : sans photo, un clic ouvre directement le sélecteur de fichier.
  - **Corbeille et Customize des contacts**, comme le Vault : suppression = corbeille (Restore,
    Delete définitif, Empty trash) ; Customize : yeux des raccourcis, croix des lignes, Done.
  - **Panneaux** : barre latérale et panneau de droite de la Library et des Contacts élargis par
    leur bord (`ui::resizable`, `Preferences::panel_widths`).
  - **Sélecteur d'heure** : un seul bloc (heures | minutes, trait de 1 px), valeurs qui roulent
    comme sur iOS à chaque pas, flèches au-dessus et au-dessous de chaque partie (comme le
    minuteur d'Android) montrées au survol.
  - **Animations** : déplier (arbre et sections de la Library, sections du Vault, blocs Toggle,
    groupes de table : `ui::unfold`), dialogues (`ui::dialog_in`), fiche du Vault et des contacts
    (`panel_in`), dossier parcouru dans un bloc médias (`page_in`).
  - **Formulaire Event / Task** : Repeat, People « + », Reminder et la date n'ouvraient rien —
    la carte du formulaire ferme ses menus sur un clic, et ce clic lui arrivait aussi (les
    boutons arrêtent désormais le leur). Recherche de Project : sa propre indication.
  - **Jour** : un « + » en haut à droite de chaque jour (semaine, mois), visible sous le pointeur
    (tête ou corps du jour : `hover_day`), ouvre le formulaire de ce jour.
  - **Sélecteur d'heure, retouche** : les flèches ne débordent plus sur le titre (place réservée
    sous et sur la ligne When) ; au survol, le bloc s'ouvre vers le haut et le bas (140 ms) en une
    seule pièce par partie, ▲ valeur ▼, sans trait entre eux.
  - **Types** : icône de dossier par défaut dans la barre latérale.
  - En suspens (faits en D-161) : ~~types partagés avec l'organisation~~ ; ~~Mac : appli des
    liens `mailto:`~~ ; ~~panneaux du Calendrier~~ ; ~~icône d'un type~~.

- **D-161 Import des contacts, parité des onglets, mouvement, types partagés** (30/11 – 01/12/2026).
  Codé sans maquette, à la demande de l'utilisateur (« tout lancer dans le code »).
  - **Import des contacts** en trois étapes comme le Vault (fichier, colonnes, revue ; page
    Contacts › Import). Colonnes reconnues par leur en-tête (`import_contacts::preview`) pour
    Outlook classique, nouveau et Outlook.com (en-têtes anglais : *First Name*, *E-mail Address*,
    *Business Street 2*… ; français : *Prénom*, *Adresse de messagerie*, *Rue (bureau)*,
    *Dép/Région (bureau)*, *Tél. mobile*… ; séparateur `,` ou `;`, UTF-8, UTF-16 ou Windows-1252),
    Google (format actuel *Organization Name*, *E-mail 1 - Label/Value*, et ancien *Organization 1
    - Name* ; plusieurs valeurs jointes par « ::: » ; *Custom Field n* et *Event n* nommés par
    leur libellé), Thunderbird (*Primary Email*, *Birth Year/Month/Day*, *Custom 1-4*), LinkedIn
    (*Connections.csv* : notes au-dessus de l'en-tête, *URL*, *Connected On*), tableurs. Colonnes
    toujours remplies par Outlook sans rien dire (Priorité, Critère de diffusion, Initiales,
    Type de messagerie, *Gender = Unspecified*…) écartées ; « Title » = civilité quand le fichier
    a aussi *Job Title* / *Fonction* ou que ses valeurs sont des civilités. Dates jour d'abord sauf
    Outlook anglais ou valeur qui le contredit (13 → jour). Une colonne sans champ dans Cleis
    devient un **champ personnalisé** (colonne des contacts, son genre deviné : date, nombre,
    adresse, e-mail, téléphone, texte ; colonne du même nom reprise). vCard : libellés d'Apple
    (`item1.X-ABLabel`, `_$!<Mobile>!$_`), année 1604 = sans année, IMPP / X-SOCIALPROFILE /
    X-ABRELATEDNAMES / X-ABDATE / GENDER / ROLE… en champs nommés dans la langue de
    l'utilisateur. Contacts déjà dans Cleis (même adresse e-mail, ou même nom et société) laissés
    de côté sauf demande ; l'import entier s'annule par Ctrl+Z. Sources : Microsoft (en-têtes
    Outlook, champs français « Rue (bureau) »…), Google (modèle d'import), forums Mozilla
    (en-têtes Thunderbird), guides LinkedIn (*Connections.csv*), rapports de bogues vCard 2.1
    (quoted-printable, CHARSET).
  - **Parité** (`docs/PARITE.md`, à relire avant toute fonction d'onglet) : Ctrl+Z / Ctrl+Shift+Z
    (Ctrl+Y) dans le Vault et les Contacts (`Session::undo_records` : l'état d'avant de chaque
    enregistrement — absent, vivant, à la corbeille ; une suppression définitive oublie les pas) ;
    Ctrl+F cherche dans l'onglet montré ; Ctrl+\ et un bouton masquent la barre latérale partout ;
    panneaux du Vault et du Calendrier élargis par leur bord ; sections des contacts, étiquettes,
    sections du calendrier et lignes de dossier des listes repliables ; raccourcis des contacts
    au clic droit comme ceux du Vault ; contact dupliqué (menu, Ctrl+D) ; carte du calendrier
    dupliquée ; corbeille du calendrier (suppression douce `delete_event` / `delete_task`,
    Restore, Delete, Empty trash, menu du clic droit) ; recherche du calendrier ; sélection
    multiple du Vault et des Contacts par Ctrl/Maj+clic, barre d'actions (favoris, export vCard,
    corbeille ; Suppr, Échap) ; onglets réordonnés par glisser (`Preferences::tab_order`,
    Settings reste dernier).
  - **Mouvement** : surlignage des commandes segmentées et contour de l'onglet actif qui glissent
    (mesure des enfants à l'image précédente, `ui::slide_seg` / `slide_under` / `slide_layer`) ;
    semaine ou mois suivant qui arrive de son côté ; message qui monte et s'efface ; coche qui
    grandit ; barre latérale réaffichée qui glisse ; ligne choisie en fondu ; barres Customize et
    de sélection qui se déplient. Non fait (raisons dans PARITE.md) : sorties, survols, lignes
    d'une liste virtualisée.
  - **Types de contact d'une organisation** partagés : enregistrement `ctype` (type + définitions
    de ses champs, `SharedType`) dans son « Uncategorized » ou son premier dossier de contacts ;
    reçus, ils rejoignent les types et leurs champs les colonnes des contacts (mêmes ids, donc
    mêmes valeurs). Serveur 0.3.1 nécessaire (`RECORD_KINDS`). Icône d'un type choisie au clic
    droit (`ContactType::show_icon`), où il se supprime aussi (ses contacts redeviennent Default).
  - **Email sur Mac** : appli des liens `mailto:` lue par `NSWorkspace URLForApplicationToOpenURL`
    puis l'identifiant de son bundle (comme Chromium) ; navigateur ou aucune appli → adresse
    copiée.
  - **Dossiers médias** : icône serveur par défaut (demande du 01/12).
  - En suspens : animations de sortie (GPUI) ; vue Cartes du Vault et des contacts sans cases
    (Ctrl/Maj+clic suffit).

- **D-162 (01/12/2026) — audit complet après la 0.3.1** (`docs/AUDIT-2026-12-01.md`).
  - Annulation de la Library : un ordre global des changements (`LibraryUi::undo_order`,
    `redo_order`, rempli par `lib_edit` quand le gardien de la page compte un pas de plus) ;
    Ctrl+Z défait le dernier changement de la Library, quelle que soit la page (une page mise à
    la corbeille depuis l'arbre revient). Pourquoi : un gardien Loro par page, et Ctrl+Z ne
    voyait que la page ouverte.
  - Calendrier : `UndoStep` porte l'état « à la corbeille » (`trashed_events`, `trashed_tasks`)
    pour que rétablir une suppression la renvoie à la corbeille ; Ctrl+Z seulement quand aucune
    boîte n'a le clavier.
  - Suppr dans la Library : seulement la page visée par son menu, jamais la page ouverte (Suppr y
    efface des blocs choisis).
  - Fiche contact › Linked : éléments du Vault, puis événements / tâches, puis pages ; la Library
    est chargée à l'ouverture des Contacts (comme pour le Calendrier).
  - Une seule écriture des tailles (`lib_files::size_text`).
  - En suspens : lots B1 à B4 de l'audit (champs relation / cumul, vues Galerie / Chronologie,
    blocs colonnes, historique des versions, export .ics, intégration Outlook / Teams).

- **D-163 (01/12/2026) — Outlook / Teams et liens .ics** (options 1, 3 et 4 choisies le 01/12).
  - **Outlook par Microsoft Graph, délégué** (`Calendars.ReadWrite`, demandé à la connexion :
    consentement incrémental, rien à changer dans l'application Entra ; une organisation peut
    l'exiger d'un admin). Chaque agenda est relu **en entier** sur une fenêtre (−31 j, +366 j)
    toutes les 5 minutes : `calendarView/delta` ne suit que l'agenda principal. Les changements
    faits dans Cleis partent d'abord (création, modification, suppression, réponse), repérés par
    l'empreinte `OutsideRef::seen`. Id d'un événement lu : UUID v5 (agenda + id Outlook), le même
    sur tous les ordinateurs (pas de doublon à la fusion des coffres). Réunion Teams créée
    seulement pour un compte pro (Graph ignore `isOnlineMeeting` sinon). Jetons : réglage scellé
    `outlook:<adresse>` du coffre.
  - **Liens .ics** (abonnements) : `https://` ou `webcal://` seulement (http refusé : un tiers
    pourrait injecter des événements) ; lecture propre (`cleis_core::ics`) : `VTIMEZONE` du
    fichier (noms Windows d'Outlook compris), `RRULE` (FREQ, INTERVAL, COUNT, UNTIL, BYDAY,
    BYMONTHDAY, BYMONTH, BYSETPOS), `EXDATE`, `RECURRENCE-ID`, annulés ignorés. Lecture seule.
  - **Publier mon calendrier** : servi par le serveur de l'organisation à `/cal/<jeton>.ics`
    (table `published`, jeton haché ; membre révoqué : plus servi). Il quitte le chiffrement de
    bout en bout par choix explicite ; niveaux Busy / Titles / Everything ; jamais les privés ni
    les événements lus d'ailleurs. Outlook.com et Google doivent joindre le serveur depuis Internet
    avec un certificat reconnu. Sans serveur : export `.ics`. Serveur 0.3.2 requis.
  - En suspens : notifications Graph (exigent une adresse publique), Google Calendar, CalDAV.

- **D-164 (01/12/2026) — Library : champs et vues (lot B1, étapes A et B des maquettes)**.
  - Champs nouveaux d'une table (`FieldKind`) : **Tags** (`Multi`, plusieurs choix d'une liste),
    **E-mail**, **Phone**, **Created** / **Last edited** (lus de la page, non saisis),
    **Relation** (lignes d'une autre table, `Cell::Pages`), **Rollup** (calcul sur un champ des
    lignes liées : Count, Sum, Average, Min, Max, Checked, Values). Le calcul se fait dans
    l'appli à l'affichage (`lib_table::rollup_text`) depuis `s.library.nodes` : rien n'est
    enregistré, donc jamais périmé, et une fusion de deux copies n'a rien à réconcilier. Sans
    ligne liée, un calcul autre que Count n'affiche rien (pas de « 0 » trompeur).
  - Vues nouvelles (`ViewKind`) : **Gallery** (cartes : couverture ou icône, titre, trois champs
    au plus), **List** (une ligne par page, champs courts à droite), **Timeline** (barres de la
    date de début à `View::until` ; à la création, les deux premiers champs date ; aujourd'hui
    marqué d'un trait passé sous les barres).
  - Lignes cochées d'une table large : la barre (Duplicate, Delete, ×) est posée sous la zone
    qui défile de côté, sur la largeur visible ; dans la table, elle sortait de l'écran.
  - Pourquoi : parité avec Notion pour les bases (relations et rollups sont ce qui fait d'une
    table une base) ; maquettes dans l'appli (D-159), en attente de validation.
  - En suspens : étape C (blocs colonnes, sommaire, signet, équation, bloc synchronisé), étape D
    (rétroliens, historique des versions par Loro, commentaires, pleine largeur, PDF), étape E
    (extraits dans la recherche, sélection multiple du calendrier).

- **D-165 (01/12/2026) — Comptes Outlook et Google, couleur des agendas, From Cleis replié**
  (retours du 01/12 : maquettes D-163 et D-164 validées).
  - **Google Calendar** en lecture et écriture, sur le modèle d'Outlook : `Source::Google`,
    `Provider` (Microsoft, Google). Droits demandés : `calendar.calendarlist.readonly` et
    `calendar.events` (les plus étroits qui suffisent ; « sensibles » pour Google : à déclarer
    sur l'écran de consentement du projet Google Cloud et à faire vérifier par Google, 3 à 5 jours
    ouvrés ; sans cela, écran « application non vérifiée » et 100 utilisateurs au plus. Réglage
    fait par l'utilisateur, pas par la session). Lecture : `events.list` avec `singleEvents=true`,
    `timeMin` / `timeMax` (même fenêtre qu'Outlook ; le jeton de synchronisation de Google ne
    se borne pas par dates), toutes les 5 minutes. Écriture : création (`conferenceDataVersion=1`
    pour un lien **Meet**), modification, suppression (404 / 410 = déjà fait), réponse (Google n'a
    pas d'appel « répondre » : ma ligne dans `attendees` est changée, les autres gardées),
    `sendUpdates=all`. Jeton : `gcal:<adresse>` scellé ; rafraîchi sans `scope`.
  - Section **Accounts** (au lieu d'« Outlook ») dans la barre latérale et Settings › Calendar :
    tous les comptes, avec l'adresse au-dessus de leurs agendas quand il y en a plusieurs.
    « Connect an account » ouvre un menu Outlook ou Microsoft 365 / Google ; l'adresse avec
    laquelle la personne a rejoint l'organisation est passée en `login_hint` (un clic).
    Pas de liaison automatique profil Cleis ↔ compte Microsoft : chacun se connecte une fois ;
    un admin Microsoft 365 peut donner l'accord pour tout le tenant (`/adminconsent`), ce qui
    supprime l'écran d'accord, pas la connexion.
  - Jetons : chaque connexion a les siens (`outlook:`, `gcal:`, synchronisation du coffre,
    organisation) ; Microsoft ne révoque pas un ancien jeton de rafraîchissement quand il en
    délivre un autre ; Google garde 100 jetons par compte et par client (le plus ancien tombe
    au-delà).
  - **Couleur d'un agenda** (compte ou lien) : Default (aucune, comme mes événements), la palette,
    ou la sienne par la roue (`OutsideCal::own`, `WheelFor::Subscribe`, `WheelFor::Calendar`) ;
    choisie dans « Subscribe to a calendar » et changée ensuite par la pastille dans Settings.
  - **From Cleis** replié par défaut (clé `cal-sec-cleis-open` : ouvert quand elle est là) ; le
    haut de la barre latérale du calendrier défile, From Cleis et la corbeille restent en bas.
  - En suspens : vérification Google des droits sensibles (utilisateur) ; notifications push
    (Graph, Google `watch`) qui demandent une adresse publique ; CalDAV (iCloud).

- **D-166 (01/12/2026) — retours sur les maquettes D-165** (toutes validées).
  - **Plus de corbeille dans le calendrier** (remplace la partie corbeille de D-161, demande de
    l'utilisateur) : Supprimer efface l'événement ou la tâche, Ctrl+Z le remet. Exception
    invisible : un événement d'un compte (Outlook, Google) déjà connu du compte attend dans
    `trash_events` que sa suppression parte, puis est effacé. Ce que la 0.3.1 avait mis à la
    corbeille est effacé au chargement.
  - **From Cleis** : volet du bas, une ligne fine replié (en-tête 24 px, rouage gardé), flèche vers
    le haut replié et vers le bas ouvert (`ui::panel_head`) ; il se déroule de haut en bas
    (hauteur qui grandit en 180 ms).
  - **Going?** : la commande entoure ses trois options au lieu de prendre toute la largeur.
  - **Tables de projets** (modèle Project table) : No. › Project › Client ; Type proposé dans les
    options du modèle mais décoché. Les tables existantes gardent leurs colonnes.

- **D-167 (01/12/2026) — avant la 0.3.2 : recherche et sélection du calendrier** (audit B1.5,
  B2.3 ; « tout ce qui manque avant la nouvelle release »).
  - Recherche de la Library : sous une page trouvée par son texte ou ses valeurs, la ligne où sont
    les mots, eux surlignés (`text::find_folded` : la place des mots dans le texte d'origine,
    accents et casse ignorés ; `text::snippet`).
  - Calendrier : Ctrl+clic (Cmd sur Mac) ou Maj+clic ajoute une carte à la sélection (la carte
    montrée la rejoint) ; barre flottante « N selected · Duplicate · Delete · × » ; Suppr et
    Ctrl+D agissent sur toutes ; un seul Ctrl+Z les rend ; Échap ou un clic dans le vide les
    laisse.

- **D-168 (01/12/2026) — avant la 0.3.2 : la page** (audit B1.1, B1.4).
  - **Liée depuis** : sous le titre, « Linked from N pages » (mention ou lien dans le texte, bloc
    qui la montre, relation d'une table), déplié en lignes ouvrables.
  - **Pleine largeur** (menu de la page) : `Meta::wide`, la page suit la fenêtre.
  - **Export PDF** (menu de la page) : écrit directement (`page_pdf.rs`), A4, Geist embarquée en
    police CID TrueType (Identity-H, carte ToUnicode : tout caractère de la police s'imprime, se
    cherche et se copie ; les emoji, absents de Geist, sont laissés), titres, listes, cases,
    citations, encadrés, code, séparateurs, tableaux simples, numéros de page. Vérifié par
    `qpdf --check` et `pdftotext`. Pourquoi pas une bibliothèque : `printpdf` ou `krilla`
    ajoutaient une mise en page à apprendre pour ces quelques blocs ; `ttf-parser` et `flate2`
    étaient déjà dans l'arbre.
  - **Historique des versions** : Loro garde la date de chaque changement
    (`set_record_timestamp`, les changements à moins d'une minute fusionnés) ; panneau à droite :
    versions, auteur, aperçu ; « Restore this version » = `revert_to` (un nouveau changement :
    rien n'est perdu, Ctrl+Z le défait, un autre ordinateur le fusionne). Les pages d'avant la
    0.3.2 n'ont pas de dates : « Before versions were kept ».
  - **Commentaires** : sous la page, chacun sa clé dans la carte `comments` du document (deux
    personnes commentant en même temps gardent les deux), résolus repliés, Entrée envoie.
  - **Champ ID** : numéro donné à la création de la ligne, jamais réutilisé (au-dessus de tous
    ceux de la table, corbeille comprise) ; ajouté à une table, il numérote les lignes de la plus
    ancienne à la plus récente. Created / Last edited montrent déjà qui (visage) : pas de champs
    « by » à part.

- **D-169 (01/12/2026) — panneaux qui sortent, fenêtre de côté, champs de recherche**
  Demande du 01/12 (tour d'interface avant la 0.3.2).
  - **Fermeture des panneaux** : chaque barre latérale (Vault, Contacts, Library, Calendar), le
    panneau de droite du calendrier et les inspecteurs du Vault et des Contacts glissent hors de
    l'écran en 180 ms (`ui::side_out`, `LEAVE_MS`), au lieu de disparaître. `Session::leaving`
    garde l'heure du départ (`mark_leaving` redessine à la fin) ; l'inspecteur garde l'élément
    quitté (`leaving_entry`, `leaving_contact`) le temps de l'animation.
  - **Fenêtre de côté du calendrier** : le panneau (tâches, invitations) et la carte d'un
    événement ou d'une tâche sont une même fenêtre ; passer de l'un à l'autre anime la largeur
    (`move_to("cal-panel")`) au lieu de rejouer l'entrée. L'entrée ne joue qu'à l'ouverture.
  - **Champs de recherche** : tous passent par `ui::search_box` (croix d'effacement alignée à
    droite, 20 px), Quick Access compris. Contour des champs : 1 px teinté par l'accent au focus
    (`focus_ring = false` de gpui-component), plus d'anneau extérieur.
  - **Customize des Contacts** : pastille rouge avant le nom, comme le Vault (colonne de croix à
    droite retirée).
  - **Glisser des onglets** : la place se choisit par la position du pointeur (moitié gauche d'un
    onglet : avant lui), une barre d'accent montre l'endroit ; lâcher sur un onglet compte aussi.
  - **Bouton qui ouvre un menu** : un second clic le ferme. La couche « clic ailleurs » note le
    menu qu'elle vient de fermer (`menus_closed_at`, `just_closed`), le bouton ne le rouvre pas
    dans la même image (Columns, couleurs et comptes de Settings › Calendar).

- **D-170 (01/12/2026) — connexion sans navigateur d'office, agenda en même temps, ce que garde
  une place**
  - **Connexion Microsoft / Google** (premier lancement, Account, Sync & backups) : la boîte
    s'ouvre sans ouvrir le navigateur ; on coche « Custom folder » et « Connect my calendar
    too », puis **Continue** ouvre la page. Cocher une case après Continue ramène à Continue
    (la connexion en cours, qui demandait d'autres droits, est abandonnée). Pourquoi : le
    navigateur ouvert d'office passait devant la case du dossier (demande du 01/12).
  - **Agenda avec le coffre** : Microsoft, `Calendars.ReadWrite` ajouté à la même page de
    consentement ; Google sans dossier choisi, `calendar.calendarlist.readonly` +
    `calendar.events` ajoutés à `drive.appdata`. Google avec dossier choisi : le sélecteur de
    Google n'accepte que `drive.file` seul (doc. Google Picker pour applis de bureau), l'agenda
    est donc une seconde page, ouverte une fois le coffre ouvert. Les droits reçus sont lus dans
    la réponse (`Grant::scopes`) : Google laisse décocher un droit ; sans les droits d'agenda,
    seconde page aussi. Le compte d'agenda reçoit le même jeton de renouvellement (gardé à part,
    `outlook:` / `gcal:`), ses agendas listés par `outlook::adopt` (le jeton renouvelé s'il a
    vieilli pendant la saisie du mot de passe). Au premier lancement, la demande attend l'ouverture
    du coffre (`CleisApp::calendar_after`, repris dans `enter`).
  - Conséquence : « Revoke access » de Google retire aussi l'agenda quand il a été donné sur la
    même page (Google révoque toute l'autorisation).
  - **Ce que garde une place** (menu « … » de chaque place de Sync & backups, « Kept here ») :
    Contacts, Calendar, Library pages, Library files ; les éléments du coffre, dossiers et
    réglages vont toujours. Pages retirées emportent leurs fichiers, fichiers remis ramènent les
    pages. Une place partielle porte la pastille « Partial » (ce qui manque en info-bulle).
    Mécanique (`cleis_store::LeftOut`) : les sortes laissées dehors ne sont ni prises de la place
    ni écrites dans sa copie ; le choix est écrit dans le fichier de la place (`meta.left_out`,
    `left_out_at`) et dans `.sync.json` (`Kept`) : le plus récent gagne, chaque ordinateur suit
    la place. Les copies datées sur cet ordinateur restent complètes.
  - En suspens : une 0.3.1 ou plus ancienne ignore le choix et remet tout dans la place.

- **D-171 (01/12/2026) — Library, étape C : colonnes, sommaire, signet, équation, bloc
  synchronisé, aperçu d'une page** (`screens/lib_blocks.rs`, `math.rs`, `cleis_core::web`).
  - **Colonnes** (`BlockKind::Columns`) : rangées dans `Block::tabs` comme les onglets (une
    colonne = un `BlockTab`, titre vide), donc fusionnées par Loro de la même façon. « / »
    Columns en fait deux, une ligne dans chacune ; au survol, « + » dans la marge droite ajoute
    une colonne, « × » d'une colonne la retire, ses blocs passent sous les colonnes (la dernière
    colonne restante laisse place à ses blocs). Les boutons de survol restent dans la zone de
    survol de leur groupe et ne se recouvrent pas (deux clics partaient sinon).
  - **Sommaire** (`Toc`) : calculé au rendu depuis les titres H1–H3 de la page ; un clic fait
    défiler la page jusqu'au titre (position relevée au dessin, `heading_mark`,
    `LibraryUi::page_scroll`).
  - **Signet** (`Bookmark`) : l'adresse tapée après « / » Bookmark ; la page est lue hors du fil
    de l'interface (1 Mio au plus, HTTPS), son titre, sa description et le nom du site tirés de
    `og:*`, `twitter:*`, `description`, `<title>` (`cleis_core::web::card`) et gardés dans le
    bloc (`text`, `view`, `icon`) : la carte s'affiche sans réseau ensuite ; « Read the page
    again » la relit. Sans image d'aperçu (une image distante chargée à chaque affichage
    révélerait la lecture ; à voir si demandé).
  - **Équation** (`Equation`) : LaTeX composé par RaTeX (moteur compatible KaTeX en Rust pur,
    polices KaTeX embarquées, MIT / OFL), dessiné en SVG aux glyphes vectorisés, à la couleur
    du texte du thème ; en saisie, le LaTeX en police mono et le résultat dessous ; LaTeX non
    compris : en rouge. Dans le PDF, la formule est tracée en contours (pas en image) ; en
    Markdown, `$$…$$`. Pourquoi RaTeX : pur Rust (pas de moteur JavaScript ni de WebView),
    couverture KaTeX, sortie vectorielle réutilisable pour le PDF.
  - **Bloc synchronisé** (`Synced`) : l'original garde ses blocs (`children`) ; une copie
    pointe dessus (`target = block:<page>/<bloc>`) et montre et modifie ses blocs dans la page
    où elle est (les modifications vont à la page de l'original). « / » Synced block : nouveau,
    ou un des blocs synchronisés de la Library (recherche). Menu : « Go to the original »,
    « Unsync » (copie ordinaire des blocs). Original supprimé : la copie le dit. PDF et
    Markdown impriment les blocs de l'original (`with_synced`).
  - **Aperçu d'une page liée** : un lien vers une page peut se montrer en carte (titre, icône,
    quatre premières lignes) ; menu « Show its preview » / « Show as a line » (`view = preview`).
  - En suspens : largeur des colonnes à la main ; glisser un bloc à côté d'un autre pour créer
    des colonnes (comme Notion) ; image d'aperçu des signets.

- **D-172 (01/12/2026) — la place tient un autre coffre.** Ajouter un compte à synchroniser
  après un coffre local bloquait (`OtherVault` : identités différentes). Désormais : coffre local
  vide → la copie en ligne remplace celui-ci sans question ; sinon une boîte demande
  **Fusionner** (tout est rescellé avec les clés de ce coffre, `Vault::import_from`),
  **Fusionner, remplacer les identiques** (même identité : nom + utilisateur + adresse, nom +
  e-mail, titre + jour) ou **Utiliser la copie en ligne** (celui-ci gardé en sauvegarde datée,
  puis ouverture avec le mot de passe de l'autre). Les deux premiers demandent le mot de passe
  du coffre en ligne. Écran `screens/other_vault.rs`.
  - Pourquoi : la fusion sans déchiffrer (D-70) suppose les mêmes clés ; deux coffres créés
    chacun de leur côté n'en ont aucune en commun.
  - Coffre en ligne sans mot de passe (demande du 01/12) : la clé gardée à côté de lui dans le
    compte (D-96) l'ouvre sans rien saisir ; sinon sa clé de récupération est demandée à la place
    du mot de passe. Ensuite cet ordinateur l'ouvre avec « Rien » (réglable dans Account). Sans
    mot de passe, ni clé de récupération, ni clé dans le compte : il faut d'abord lui donner un
    mot de passe sur un ordinateur qui l'ouvre (le message le dit).
- **D-173 (01/12/2026) — stockage d'une place.** (1) Une place qui n'a pas changé depuis la
  dernière synchronisation n'est pas relue (version : sha GitHub, eTag OneDrive, `id:version`
  Google, ETag WebDAV ; SFTP relit). (3) Les fichiers de la Library ne vont plus dans la copie
  du coffre : un fichier par morceau à côté (`<coffre>.f.<id>.<n>.<sha16>`), table
  `files_apart` dans la copie ; seuls les morceaux nouveaux partent, seuls ceux qui manquent
  viennent. (5) L'historique d'une page est réduit à 90 jours (instantané Loro « shallow »)
  quand au moins 50 changements sont plus anciens ; une copie reçue plus ancienne est prise
  telle quelle si elle couvre la nôtre. Écartés par l'utilisateur : (2) compression, (4)
  déduplication.
- **D-174 (01/12/2026) — NAS par WebDAV.** Place « NAS » (Synology : paquet WebDAV Server,
  HTTPS 5006 ; QNAP ; Nextcloud) : adresse du dossier, utilisateur, mot de passe scellé dans le
  coffre. HTTPS seulement ; le certificat du NAS (souvent auto-signé) est montré à la première
  connexion puis épinglé (comme la clé SFTP). Écritures conditionnelles (`If-Match`,
  `If-None-Match: *`) : deux ordinateurs ne s'écrasent pas. Aussi pour restaurer et pour les
  sauvegardes de l'organisation.
  - Noms (demande du 01/12) : menu « Add a place » : Google Drive, OneDrive, NAS, SFTP,
    GitHub, Folder, chacun expliqué par une info-bulle, jamais de parenthèse dans un libellé.
    Création d'organisation : « Cleis server » (Install on : NAS, Linux server, This computer)
    et « Shared folder, no server ».
  - En suspens : HTTP simple refusé (un NAS sans certificat doit activer HTTPS).
- **D-175 (01/12/2026) — chiffrement de bout en bout par défaut.** Tout espace créé (boîte
  New space, imports, contacts de l'organisation, « Uncategorized », calendrier) l'est en
  End-to-end ; Standard reste un choix. Pourquoi : demande de l'utilisateur ; le serveur ne
  peut alors rien ouvrir, même avec la clé de l'organisation. Contrepartie : un admin qui n'est
  pas membre d'un espace ne peut pas y rendre l'accès ; la clé de récupération hors ligne reste
  la voie de secours.

- **D-176 (01/12/2026) — réglages réorganisés, sous-sections, appareils.** Demande : « tout est
  désordonné ». My account : Account (connexion, ouverture, 2FA, verrouillage, presse-papiers,
  suppression du compte), Devices, General (apparence, langue et région, démarrage, mises à
  jour), Navigation (onglets, raccourcis de la barre latérale), Autofill, Keyboard shortcuts,
  Sync & backups (sans export ni suppression du compte, déjà ailleurs), Calendar, Library,
  Import & export. Organisation : Profile (identité, clé de compte, sortie de Account),
  Members, Spaces, Security policy, Encryption (la clé du serveur part dans Server), Server
  (clés du serveur, « Delete organization »), Sync & backups, Import & export. Ids internes
  gardés (`Preferences`, `Shortcuts`, `Library files`) ; seuls les noms montrés changent.
  - **Sous-sections** (comme Revel) : chaque carte titrée d'une page est listée sous le nom de
    la page ; un clic fait défiler jusqu'à elle (220 ms, sans animation si le système demande
    moins de mouvement) et l'entoure d'un trait de 1 px à la couleur d'accent, tenu 1 s puis
    effacé en 0,4 s ; la carte en haut de la zone est marquée. Mécanisme générique
    (`ui::subs`) : `section` prend une place, `section_title` la nomme, une marque dans la
    carte retient sa position et dessine le trait ; l'ordre est celui des positions dessinées.
  - **Devices** : l'onglet était vide pour un coffre synchronisé sur trois PC (il ne montrait
    que les sessions d'un serveur d'organisation, aucune dans un dossier partagé). Chaque
    ordinateur écrit sa ligne dans le coffre (`device` : nom, système, version, vu le…), au
    plus une fois par heure ; la synchronisation la porte aux autres. « Forget » l'ôte (elle
    revient si l'ordinateur ouvre encore le coffre). Les sessions du serveur suivent.
  - Totaux de la liste (signalé le 01/12) : un abonnement Off ou Pending n'est plus compté
    dans le total par mois / par an ni dans le prix d'un groupe de noms identiques.

- **D-177 (01/12/2026) — presse-papiers vidé après le collage ; plusieurs comptes par app.**
  - Réglage personnel (Account › Clipboard › « Clear after the first paste ») et règle
    d'organisation (Security policy › « Clear the clipboard after a paste », pour ses
    éléments) : la valeur copiée sert à un seul collage. Windows : rendu différé
    (`SetClipboardData` sans données, `WM_RENDERFORMAT` au collage, presse-papiers vidé 0,8 s
    après si Cleis en est toujours propriétaire), avec les formats qui l'excluent de
    l'historique et du presse-papiers cloud. macOS : élément promis (`NSPasteboardItem` +
    fournisseur, `pasteboard:item:provideDataForType:`), marqué « concealed », vidé 0,8 s après
    si `changeCount` n'a pas bougé. Le délai habituel reste la limite s'il n'est jamais collé.
    Linux : copie ordinaire. Code dans `cleis-autofill/src/platform/{windows,macos}_clip.rs`,
    vérifié par clippy pour les deux cibles, à essayer sur les machines de l'utilisateur.
    Limite connue : une app qui lit le texte pour décider d'activer « Coller » consomme le seul
    collage (cas rare : la plupart testent seulement la présence du format).
  - Apps liées : une app peut avoir plusieurs comptes. Le premier élément choisi dans Quick
    Access pour une app est lié ; un autre l'est aussi s'il correspond à l'app par lui-même
    (nom dans le titre, site), jamais un élément trouvé par une recherche. Avec plusieurs
    comptes, « Fill best match » ouvre Quick Access avec eux en tête. Settings › Autofill les
    groupe sous l'app (« 2 accounts »).

- **D-178 (01/12/2026) — violet par défaut, README.** Accent par défaut : le violet `#494a6a`
  donné par l'utilisateur (D-99), premier de la liste ; les boutons pleins le gardent (encre
  blanche), traits et texte d'accent relevés à 3,6:1 (`with_accent`). Les coffres qui ont déjà
  un accent le gardent (on ne distingue pas un bronze choisi d'un bronze par défaut). README en
  anglais seulement, illustré : bannière tirée de la capture du Vault
  (`design/tools/readme_banner.py`), captures en thème sombre quantifiées à 256 couleurs dans
  `docs/images/` (données fictives). La licence du dépôt n'est pas libre (`LicenseRef-Proprietary`) :
  le README ne dit pas « open source ».

- **D-179 (01/12/2026) — retouches du soir et rappel des renouvellements annuels.**
  - Formulaire Event / Task : Tab passe de l'un à l'autre (nouvel élément ; l'action Tab de la
    boîte et la touche du formulaire, une seule bascule par appui) ; projet : un nom tapé qui
    n'existe pas devient une ligne de la table des projets (« New project “…” »). Molette sur
    les flèches des cases heures / minutes. My Tasks : la date d'abord, « Today », « Tomorrow »
    ou le jour en petit gris à côté ; lignes des jours sur un gris léger (`surface_active`).
  - Rappel : 14 jours avant le renouvellement d'un abonnement annuel en cours (Active, Renew
    soon), une notification dans la cloche (montrée même sans l'onglet Calendar), Open montre
    l'élément, « Tomorrow » la repousse d'un jour, la croix l'écarte. Désactivable : Settings ›
    General › Notifications › Yearly renewals (allumé par défaut). Off, Pending et mensuels non
    rappelés.
  - Transfert d'une organisation vers un autre serveur : prévu pour la 0.3.3, maquette d'abord
    (accord du 01/12).

- **D-180 (01/12/2026, soir) — retours sur la 0.3.2.**
  - Library, clic droit d'une page : « Full width » est une case à cocher (case de 14 px à la
    place de l'icône, `ui::tick_box`), le menu reste ouvert quand on la coche (charte § 6) ;
    « Header row » d'un tableau simple de même. Les coches qui désignent un choix parmi
    plusieurs (tri, « Top level », genre de bloc) restent des coches.
  - Commentaires d'une page : plus affichés par défaut ; ils se placent par « / » › Comments
    (bloc `BlockKind::Comments`, `comments` dans le document Loro : une version plus ancienne le
    lit comme une ligne de texte vide), où le fil s'affiche avec sa case de saisie. Une page déjà
    commentée sans ce bloc garde ses commentaires en pied (rien ne disparaît).
  - Apps liées, plusieurs comptes (complète D-177) : un compte choisi dans Quick Access pour une
    app déjà liée est lié aussi quand il ressemble aux comptes liés (même nom, ou même site), en
    plus de ceux qui correspondent à l'app par eux-mêmes (`autofill::like_linked`). Relevé :
    six éléments « Riot - EU » (un par compte) dont seul le premier était lié, leur nom n'étant
    pas dans le titre « Riot Client ». Un élément sans rapport rempli depuis Quick Access reste
    non lié.
- **D-181 (01/12/2026) — déplacer une organisation (0.3.3), maquette 54 à valider.** Settings ›
  Server › Move (Super Admin) › « Move… » : la page Server devient « Move <nom> » en trois
  étapes (charte § 6, assistant) :
  1. Where to : la place actuelle, puis les mêmes choix qu'à la création (Cleis server : NAS,
     Linux server, This computer ; Shared folder, no server), mêmes champs.
  2. Copy : tout est copié tel quel, scellé (espaces, membres, éléments, fichiers de la Library,
     journal), puis compté et vérifié sur la nouvelle place ; barre et comptes ; « Stop ».
  3. Switch members : l'ancienne place passe en lecture seule et indique à chaque appli la
     nouvelle (message signé, nouvelle empreinte) ; chaque appli suit à sa prochaine
     synchronisation ; liste des membres « Moved » / « Waiting » (vu pour la dernière fois) ;
     ancienne place gardée en lecture seule 30 jours, « Retire now ».
  Côté membre : rien à faire ; la cloche dit « <organisation> moved · Now on <adresse> ».
  Maquettes dans l'appli : `--tab settings --page server [--menu move-where|move-copy|
  move-switch]`, `--menu move-notice` (`screens/org_move.rs`). Code de la copie et du message
  signé après validation.

- **D-182 (02/12/2026) — audit complet avant mise en service.** Demandé par l'utilisateur
  (« tout ce qui peut être vérifié doit l'être »). Rapport : `docs/AUDIT-2026-12-02.md` (méthode,
  constats par gravité, lots A à E). Rien n'est corrigé dans l'appli sans accord sur les lots ;
  seuls les outils ont changé : `appshots.sh` (7 noms en double, 26 états ajoutés), `demo.rs`
  (captures françaises de la Library), deux essais gardés (`audit_every_slash_tool`,
  `audit_every_menu_line` : chaque outil du « / » et chaque ligne des menus du clic droit, sans
  plantage). Bloquant relevé : « Move… » (D-181) visible dans l'appli réelle alors que
  l'assistant n'est qu'une maquette. En suspens : choix des lots par l'utilisateur.

- **D-183 (02/12/2026) — corrections de l'audit D-182, lots A à E, avant la 0.3.3.** Demandé
  par l'utilisateur en autonomie complète (« fais-les tous… lance un brouillon 0.3.3 »).
  Choix faits seul, avec leur raison :
  - Déplacer une organisation (D-181) : l'entrée « Move… » n'apparaît que dans la démo
    (`org_move::shown`, posé par `--demo`). La copie et le message signé changent le serveur et
    le dossier partagé ; pas codés en une nuit sans la validation de la maquette 54.
  - Tables du Vault et des Contacts : une colonne ne descend plus sous les 3/4 de sa largeur
    (`ui::col_min`), un montant et le code 2FA jamais (`keeps_width`) ; au-delà la table défile de
    côté (`ui::table_x`, barre en bas). Remplace la règle 0.2.4 « jamais plus large que la
    fenêtre » (un prix devenait « 2.50 »). Largeur par défaut d'une colonne : au moins son
    en-tête traduit (`ui::heading_fit`).
  - Export Markdown / copie / PDF d'une page : `blocks_markdown_with` + `lib_blocks::export_lines`
    disent ce que tiennent lien, table, tâches, pages, fichier, dossier, commentaires, sommaire ;
    les onglets gardés ; les mentions `cleis:` écrites par leur nom (`plain_mentions`).
  - « / » › Lien ou Table liée : la ligne reste du texte pendant la recherche ; ce que « / »
    crée (table, page, collection, dossier médias) suit Ctrl+Z / Ctrl+Y de son bloc
    (`LibraryUi::made_from`, `library::made_follow`, sans pas d'annulation à lui).
  - Calendrier : la barre se replie par paliers (recherche plus étroite, Weekends sans libellé,
    Grid / Team en icônes) et la barre latérale cède avant que la barre passe sur deux lignes
    (`BAR_MIN`) ; vue Month : chaque semaine garde ce qu'il lui faut puis partage le reste
    (`Session::win_h`), elle défile quand la fenêtre est trop basse ; Reminders se replie comme
    From Cleis (`cal-sec-reminders`, ouvert par défaut ; demande du 02/12 01:57) ; rappels
    identiques (même titre, même jour, même table) en une ligne « ×2 ».
  - Montants en français `1 679,76 €` (« En suspens » 15 réglé), dates stockées montrées comme
    les autres, sauvegardes nommées par leur date (secondes si deux dans la minute), mois en
    minuscule dans une date française, noms des touches traduits.
  - Animations : cartes du mois et de Team, dossiers et espaces de la barre latérale, lignes du
    panneau Columns, onglets de vues, lignes de la vue Calendar d'une table glissent (`Flip`,
    `item_inline`, `fitted`) ; Full width et le formulaire agrandi changent de largeur en
    `MOVE_MS` (`move_to`).
  - Cohérence : un lien vers un contact passe par `show_contact` (comme le calendrier), un
    contact à la corbeille garde son nom ; le « ⋯ » d'un dossier ouvre son menu du clic droit ;
    barres de sélection : Dupliquer dans le Vault, « Move to trash » partout où l'élément va à
    la corbeille ; une coche à gauche pour un choix, une case pour un réglage (D-180) ; Cancel
    toujours bordé ; ⓘ à côté du titre ; 20 boutons à icône reçoivent leur info-bulle ;
    Settings › Shortcuts liste aussi les touches intégrées ; titre de page = libellé de la
    navigation ; pluriels (`i18n::plural`).
  Laissé, avec raison : la barre d'outils du texte reste au-dessus de la sélection (en dessous,
  elle cachait la ligne suivante) ; My Tasks + fiche en petite fenêtre se posent sur les jours
  (D-156) ; Grid / Team restent sans organisation (moi et les personnes montrées) ; la phrase
  du code d'invitation reste visible (consigne à suivre une fois).
  En suspens (maquette d'abord, règle « maquette avant code ») : un seul panneau Columns pour
  Vault, Contacts et Library (glisser + case contre flèches + interrupteur) ; le mode Customize
  des Contacts comme celui du Vault ; une même page de corbeille pour les trois onglets ; une
  même mise en page Activity / Health / Settings ; la grille de New page ; le déplacement d'une
  organisation (D-181).

- **D-184 (02/12/2026) — maquettes 55 validées, demandes du 02/12 au matin.** Maquettes 55
  (canevas, page « 55 · Consistency ») validées par l'utilisateur : 55a A, 55b, 55c, 55d A, 55e A+B.
  - Colonnes (55a A) : Library › Columns devient le menu sous son bouton, comme Vault et Contacts
    (Shown puis Hidden, poignée pour glisser `FieldDrag`, case, › pour régler la colonne sur place,
    Add a column) ; les boutons « Filter » et « Columns » de la Library prennent la forme texte du
    Vault (Filter · n). Les filtres étaient déjà en menu dans Vault et Library ; les Contacts n'ont
    pas de filtre (en suspens 19).
  - Customize des Contacts (55b) : poignée et croix sur les lignes, poignée et croix sur les
    dossiers (glisser = ordre, `space_order` tient aussi les dossiers de contacts), croix au rouge
    doux (`danger_text`, croix sombre) partout, Vault compris. Étiquettes : pas d'ordre à glisser.
  - Corbeille commune (55c) : `trash::common` (Trash, nombre, Empty trash ; Name, From, Deleted ;
    Restore et Delete au survol ; même état vide) pour Vault, Contacts, Library. Date = `updated`
    pour un élément ou un contact (pas de date de suppression propre).
  - Health et Activity dans le cadre de Settings (55d A, `ui::tool_frame`) : à gauche les sortes
    (Health : Summary, Weak, Reused, Over a year old, No 2FA ; coffres ; espaces — Activity :
    les actions, les membres), au milieu titre, recherche, filtres restants, liste.
  - Change (55d) : la carte de la maquette 43 sert partout : le mot de passe actuel (œil), le
    nouveau proposé (modifiable, ↻), « Change it on the site » (`https://hôte/.well-known/
    change-password`, URL normalisée par le W3C), Cancel, Apply. Le bouton Generate du champ est
    retiré : clic droit › Generate a password ouvre la même carte.
  - New page (55e) : liste compacte par défaut (nom, description, Entrée sur le choisi) ; l'icône
    `widen` passe à liste + aperçu de la structure du modèle (`template_preview`), largeur animée
    (`Moves`), aperçu en fondu (`ui::fade_in`). Choix gardé le temps de la session. « In » choisit
    la section (organisation ou Private) : `new_page_in`.
  - Library : icône `widen` / `narrow` en haut à droite d'une page pour la pleine largeur
    (`ui::width_button` : l'icône change d'état en s'ouvrant ou se refermant, même bouton dans
    New page) ; onglet
    Cleis icons d'abord et ouvert par défaut, recherche dans les deux onglets, ~50 icônes Cleis de
    plus (dessinées pour Cleis, `icons.js`).
  - Saisie à choix (cellules de la Library) : `ui::KeyNav` — flèches haut / bas (la liste défile
    jusqu'à la ligne), Entrée = la ligne choisie, la première tant qu'on tape. Le formulaire Task
    prenait déjà le premier trouvé à l'Entrée ; ses flèches restent à faire.
  - Calendrier : volets From Cleis et Reminders se replient en animation (`ui::fold_out`) ; la
    fiche d'une tâche se ferme au clic ailleurs ; toutes les cartes ont la même hauteur (titre puis
    durée et visages), cartes sur plusieurs jours comprises (`LANE_TALL` ; semaine : tant que
    leurs lignes laissent 65 % de la hauteur aux jours ; mois : tant qu'une carte pleine tient
    encore dessous), la carte fine seulement quand la place manque (`TALL_H`) ;
    vue Team : le volet de droite reste, avec mes tâches et celles des personnes et groupes
    montrés ; une tâche nouvelle sans personne choisie est à son auteur (son visage) ; People d'une
    tâche = membres (soi compris, « (you) ») et un nom libre (« Use “…” », `Task::named`), plus les
    contacts (gardés pour un événement).
  - Sélection au rectangle (`marquee.rs`) : glisser depuis une zone vide trace un rectangle à
    l'accent ; cartes du calendrier (`several`), blocs d'une page (`blocks_selected`).
  - Vault : un abonnement à None avec un prix n'entre plus dans les totaux (`Plan::counts`).
  - Customize (Vault, Contacts) : sa barre (poignée, Done) passe en bas, comme celle des lignes
    cochées de la Library ; la barre d'outils reste en haut.
  - Vue Team : dans le volet des tâches, les petits visages de qui la fait (l'auteur quand
    personne n'est choisi), les noms au survol.
  - Ligne nouvelle d'une table : Ctrl+Z la retire, Ctrl+Shift+Z la remet (`new_row` la crée
    « à la corbeille » avec la date 0, puis l'en sort par un pas d'annulation ; la date 0 ne se
    montre pas dans la corbeille, Empty trash l'efface).
  - Pourquoi : demandes de l'utilisateur du 02/12 (09:54 à 10:24).

- **D-185 (02/12/2026) — déplacer une organisation (maquette 54 validée), e-mail obligatoire.**
  - Déplacement (D-181) codé d'un serveur Cleis vers un autre (This computer, NAS, serveur
    Linux), pour le Super Admin d'une organisation à serveur. Copy : le fichier du serveur tel
    quel (`GET /v1/backup` : tout reste scellé, la clé TLS comprise, donc mêmes empreintes pour
    les membres), posé sur la nouvelle place par `cleis-server restore` (ici : `host`, ailleurs :
    `nas::install(…, Some(copie), …)` par SSH), puis vérifié (`/v1/hello` avec les empreintes).
    Switch members : `POST /v1/move-out {to}` ; l'ancienne place garde `meta moved_to` et ne
    répond plus que `410 moved` (message = nouvelle adresse) sauf `/v1/hello` et `/v1/moved` ;
    chaque appli suit à sa synchronisation suivante (`Outcome::Moved` : adresse changée, toast).
    `restore` efface `moved_to` sur la copie. Les changements faits pendant la copie restent sur
    l'ancienne place (info-bulle : copier à un moment calme).
  - Pas encore : vers ou depuis un dossier partagé (format d'opérations signées, autre chose
    qu'un fichier de serveur : en suspens 20) ; « Retire now » (l'ancienne machine reste en
    lecture seule jusqu'à ce qu'on arrête son service) ; la liste des membres passés (le serveur
    ne sait pas qui a suivi). Essais : `organization_moves` (serveur), `organization_moves_here`
    (appli contre deux vrais serveurs).
  - E-mail : on ne rejoint ni ne crée une organisation à serveur sans e-mail (« Enter your
    e-mail address ») quand l'invitation n'en apporte pas (code du premier administrateur, code
    ouvert) ; « Your e-mail » dans Create an organization, rempli depuis le profil. Une invitation
    faite par un administrateur porte déjà l'adresse.
  - Pourquoi : demandes du 02/12 (11:38).

- **D-186 (02/12/2026) — kit d'urgence complet, feuille de la clé d'organisation, e-mails
  HTML (maquettes 56 validées), Library rapide avec beaucoup de fichiers.**
  - Kit (56b, 56b2, `kit.rs`) : pages A4 écrites à la main (Helvetica, Courier ; plusieurs
    pages si besoin, pied « Kept at »). Il imprime tout ce qui est à garder : coffre et comment
    il s'ouvre ; ligne pour le mot de passe maître (jamais imprimé) ; clé de récupération du
    compte imprimée seulement quand le kit est fait depuis la boîte qui vient de la montrer
    (bouton Emergency kit, `save_emergency_kit(Some(clé))`), sinon 13 cases à remplir (Cleis ne
    la garde pas) ; clé et codes de secours du code à l'ouverture ; chaque emplacement de
    synchronisation (principal, copies) avec ce que Cleis garde pour l'atteindre (mot de passe
    SFTP / NAS, clé privée SSH et sa phrase, jeton GitHub qui n'expire pas ; OneDrive, Google et
    l'appli GitHub : connexion par le navigateur, rien à noter) ; organisations (adresse,
    empreintes du serveur, rôle ; cases pour la clé de récupération de l'organisation chez un
    Super Admin) ; clé des sauvegardes d'organisation (gardée dans le coffre) ; étapes sur un
    nouvel ordinateur. Pourquoi : demande de l'utilisateur (« tous les codes et clés à noter »,
    « les clés des comptes de sync »).
  - Feuille de la clé de récupération de l'organisation (56b3) : un PDF à la place du `.txt`
    (un chemin en `.txt` garde le texte) ; « Use the recovery key » lit la clé dans ce PDF
    (`parse_recovery` essaie aussi les chaînes du PDF).
  - E-mails (56d, 56e) : texte et HTML (`multipart/alternative`, tableaux et styles en ligne).
    Invitation : qui invite (`created_by` = l'appelant), rôle, nombre d'espaces (leurs noms sont
    scellés), date de fin (UTC), trois étapes, code sur deux lignes. Code : sujet « 482 913 — … »,
    10 minutes, adresse IP qui l'a demandé (`Peer`) ; pas d'heure exacte (fuseau du serveur
    inconnu des membres).
  - Library (signalé le 02/12 : dossiers importés avec images, SVG, PDF, HTML → « Cleis ne
    répond plus ») : aperçus réduits à 480 px en tâche de fond (`small_image`, SVG par resvg
    de GPUI, PNG), trois à la fois au plus (`thumbs_busy`, la lecture des morceaux se fait sur
    le fil de l'interface) ; « Used in » d'une liste de fichiers lu une fois (`uses_index`, au
    lieu de toutes les pages relues pour chaque ligne) ; `media_summary` groupe les nœuds une
    fois ; l'arbre lit un index des enfants fait une fois par dessin (`kids_of`,
    `LibraryUi::kids_cache`, vidé avant et après la barre latérale). Essai
    `many_imported_files_stay_quick` (`CLEIS_PERF_PAGES`, `CLEIS_PERF_PHOTOS` pour grossir).

- **D-187 (02/12/2026) — envoi du serveur réglé depuis Cleis (maquette 57 validée), serveur
  Windows interne.**
  - Settings › Server : cartes E-mail, SMS et Sign-in with Google or Microsoft
    (`screens/sending.rs`), pour qui a le droit Rules (Super Admin), organisations à serveur
    seulement. E-mail : menu Fournisseur (OVHcloud MX Plan, OVHcloud Email Pro, Microsoft 365,
    Google, Custom) qui remplit serveur, port et chiffrement ; les cases restent modifiables ;
    Custom laisse remplir. Send a test (à mon adresse), Save, Turn off ; état « Set up »,
    « Working · test sent … », « Not set up · codes shown in Cleis ».
  - Serveur : `GET/POST /v1/sending` et `POST /v1/sending/test` (Perm::Rules) ;
    `App::settings` (`RwLock<Config>`, lu par `config()`), `set_sending` réécrit
    `cleis-server.toml` (`Config::save`, en-tête de notes gardé, écriture atomique) et applique
    sans redémarrer. Secrets jamais relus : mot de passe SMTP et secret client rendus `Some("")`
    quand ils existent, valeurs des en-têtes SMS `••••` ; un secret laissé vide ou `••••` garde
    l'ancien. Journal : Policy changed, note « Sending · section ». Essais `sending_set_from_the_app`
    (serveur), `server_email_set_from_settings` (appli contre un vrai serveur).
  - Serveur Windows interne (question de l'utilisateur) : gardé tel quel, pas d'installateur
    serveur à part (D-108) — on installe Cleis sur le serveur et Move › This computer depuis lui.
    Corrigé : après un déplacement « This computer », le dossier est retenu comme hébergé ici
    (`Local::host_dir`) et le service est installé aussitôt (fenêtre UAC ; jamais dans les essais
    et la démo) ; `cleis-server install` ajoute sous Windows la règle de pare-feu entrante
    « Cleis server » pour le programme (retirée par `uninstall`), le pare-feu bloquant par défaut
    les connexions entrantes.

- **D-188 (02/12/2026) — versions construites sur les machines de l'utilisateur.** Demande de
  l'utilisateur : un build GitHub prenait 40 minutes et plus (Windows refaisait les essais de la
  CI, aucun cache, les Mac à la suite) et la machine Mac Apple silicon gratuite manquait souvent
  (job annulé faute de machine, 0.3.4 et 0.3.5). Désormais : essais Linux et CI dans la session et
  sur GitHub (filet de sécurité, inchangé) ; essais Windows et Mac, puis builds, sur le PC (i7-13700K)
  et l'iMac 2019 (i9, Sequoia 15.7, Command Line Tools 16.4, cibles macOS 10.15 Intel et 11.0 Apple
  silicon construites sur lui) ; Linux (serveur musl x86_64 et arm64 par cargo-zigbuild, paquets
  QNAP) dans WSL Ubuntu 22.04 sur le PC. Scripts `tools/local/` (mêmes étapes que `release.yml`, à
  tenir ensemble), lancés par Claude par SSH (clé à lui, autorisée sur le PC et l'iMac, retirable).
  `tag.yml` ne lance plus `release.yml` que sur demande (`inputs[build]`). Brouillon créé par le `gh`
  du PC, compte matv-studio (accord de l'utilisateur : « c'est moi »). `tools/licenses.py --target`
  : les licences de la cible, pas de la machine (un build Apple silicon fait sur Intel). Mesures :
  build Apple silicon à froid 8 min 58 s sur l'iMac, image disque environ 1 minute.
  Limites : la version Apple silicon n'est jamais exécutée sur l'iMac Intel (à ouvrir sur un Mac
  M1 avant publication) ; le jour où un outil exigera mieux que Sequoia, retour au GitHub pour les
  Mac. Le brouillon de la 0.3.5 est le premier fait ainsi (Apple silicon de l'iMac, reste du build
  GitHub ; sa liste de licences Mac est celle de l'hôte Intel, 4 crates de plus, sans manque).

- **D-189 (02/12/2026) — mise à jour sur place sur Mac.** Demande de l'utilisateur : le bouton de
  mise à jour ouvrait la page GitHub, et l'image disque téléchargée par le navigateur redemandait
  « Ouvrir quand même » (Revel, lui, se met à jour sur place). Désormais `update::install` télécharge
  l'image disque du Mac (`-macos-apple-silicon.dmg` / `-macos-intel.dmg`), la vérifie contre sa
  ligne de `SHA256SUMS` (Windows garde son `.sha256`), la monte, copie Cleis.app à côté de
  l'actuelle (`ditto`, signature gardée, `codesign --verify`), puis un petit script attend la fin de
  Cleis, échange les deux et rouvre. Téléchargée par Cleis (sans `LSFileQuarantineEnabled`), la
  copie ne porte pas la marque de quarantaine : Gatekeeper ne redemande rien. Reste (signature ad
  hoc) : l'autorisation d'Accessibilité est rattachée à la signature exacte, donc redemandée après
  chaque version ; correction gratuite possible : certificat auto-signé stable (à décider).
- **D-190 (02/12/2026) — sections qui s'enroulent, rappels dans la cloche.** Retours de
  l'utilisateur avant la 0.3.5 : (1) `ui::fold_section` : les dossiers de My vault, des
  organisations et des Contacts, From Cleis et Reminders du calendrier, le bloc toggle de la
  Library se déroulent depuis leur titre et s'y enroulent (hauteur mesurée à la dernière image
  ouverte), **seulement juste après le clic** (`mark_leaving("unfold-<clé>")` /
  `("fold-<clé>")`) : avant, l'animation d'ouverture rejouait quand le volet était redessiné
  ailleurs (bord d'une fenêtre latérale glissé : Reminders se vidait et sautait). `ui::fold_out`
  retiré. `Session::leaving` prend des clés `String`. (2) Flèche du toggle : triangle plein
  (`caretR`, `caretD`). (3) Les rappels du jour du calendrier (anniversaires, renouvellements,
  lignes datées) dans la cloche de Cleis (`NoteKind::Mark`, bouton Open), sans doubler l'avis
  annuel de D-179 ; réglage Preferences › Notifications › Calendar reminders
  (`reminder_notice`, actif par défaut).

- **D-191 (03/12/2026) — 0.3.6 : serveur Windows seul, publication, transitions des réglages.**
  Demandes de l'utilisateur : (1) un serveur Windows sans l'appli complète (« Option 1 ») :
  l'archive serveur porte `windows-x64/cleis-server.exe` et ses licences (cible Windows) ;
  `cleis-server install` fait le reste (service, `%ProgramFiles%\Cleis Server`, pare-feu,
  D-187). Pas d'installateur serveur à part (D-108 : peu de fichiers). L'archive se fait après le
  build Windows : job `server-archive` de `release.yml`, `linux-build.sh archive` en local.
  L'archive de la 0.3.5 publiée n'a pas été refaite (modifier une version publiée a été refusé
  par l'environnement de Claude ; à faire par l'utilisateur s'il le veut). (2) « Publish my
  calendar » grisé : l'interrupteur ne regardait que l'organisation affichée, et n'expliquait
  rien. Désormais `outside::publish_server` : l'organisation choisie à l'allumage
  (`Publish::org`), sinon la première qui a un serveur ; la publication part vers elle par
  `in_org`, quelle que soit l'organisation affichée ; info-bulle sur l'interrupteur (dossier
  partagé : pas de serveur pour servir un lien). Essai `calendar_published_as_a_link` (vrai
  serveur, `/cal/<jeton>.ics` servi puis 404 une fois éteint). (3) Transitions de la navigation
  des réglages : la page choisie et la page quittée (`go_to_page`, marques
  `unfold-subs-<page>` / `fold-subs-<page>`) : surlignage en fondu, sommaire déroulé / enroulé
  par `fold_section` (hauteur connue d'avance : `ui::fold_height_hint`, lignes de 26 px).
  (4) « / » › Social media planning (`Pick::SocialPlanning`, comme Project table :
  `new_embedded_table(page, bloc, modèle)`). Project table y était déjà (D-153). (5) Icône des
  dossiers médias : `database` (choix de l'utilisateur), partout dans la Library.
  (6) Tri par en-tête (Vault, Contacts) : un clic trie par la colonne, un second l'inverse
  (`Preferences::vault_sort` / `contact_sort`, `ColumnSort { column, desc }` ; le menu Sort by ▸
  efface `vault_sort`) ; clé `column::SortKey` (prix à l'année, choix dans l'ordre de leur liste,
  texte replié, 2FA et secrets par leur présence, formule calculée), cases vides toujours en
  dernier. (7) Un clic sur le bord d'un panneau (lâché sans glisser : GPUI n'envoie pas de clic
  après un glissement) le remet à sa largeur d'origine (`reset_panel`). (8) Calendar › Team :
  le bouton du panneau de droite (oublié en D-184).

- **D-192 (03/12/2026) — 0.3.7 : mises à jour en direct, droits sans attente, cartes du
  calendrier, sélection multiple, Accessibilité suivie.** Demandes de l'utilisateur du 03/12.
  (1) Mots de passe lents à paraître chez un nouveau membre, droits visibles après 1,5 à 2,5 s :
  le serveur compte ses écritures (`App::changes`, canal `watch`, couche axum après chaque POST
  d'écriture réussi, lectures exclues par `reads_only`) ; `GET /v1/wait?since=&run=` répond dès
  que le compte dépasse `since`, sinon au bout de 25 s (attente longue, choix « 3. OK » de
  l'utilisateur ; `run` change à chaque démarrage du serveur). L'appli garde une attente par
  organisation (`org_live`, `OrgSession::live`), synchronise à chaque réponse, réessaie 60 s
  après un échec ; jamais en démo, essais, dossier partagé. Un changement de membre (rôle,
  espaces, export) s'affiche avant la réponse (`apply_change`), puis la vue du serveur le
  remplace. Le serveur du NAS doit passer en 0.3.7 pour en profiter. (2) Mac sans Touch ID :
  `LAPolicy::DeviceOwnerAuthentication` (mot de passe du Mac, le trousseau ouvre Cleis),
  libellés « Mac password » (`hello_biometric`). (3) Visages : `face_sized` (photo pleine,
  initiales à l'échelle) dans les notifications et partout ; une tâche sans personne montre son
  auteur. (4) Calendrier : cartes larges en vue mois tant que la place le permet (plusieurs
  jours aussi), visages sur les cartes fines ; Event ↔ Task sur une carte déjà créée
  (`form_kind` garde l'heure ; l'ancien enregistrement purgé, un pas de Ctrl+Z) ; le dernier
  choix (`CalendarPrefs::last_new`) fait le double clic ; le calendrier choisi pour un nouvel
  événement devient le défaut (`new_in`, le même que Settings › Calendar › New events).
  Settings › Members : la colonne Spaces devient une case à menu (coches), comme le rôle,
  « Nom +N » et la liste entière en info-bulle (les puces grandissaient avec les espaces). Carte
  « Sign-in with Google or Microsoft » gardée telle quelle (choix de l'utilisateur).
  (5) Rectangle de sélection : jamais au bord de la fenêtre (`near_edge`) ni pendant un
  redimensionnement de panneau. (6) Sélection multiple du Vault et des Contacts (Ctrl / Maj +
  clic, D-161) : « Move to » dans la barre (lieux injoignables grisés : un élément
  d'organisation y reste), glisser une ligne choisie emporte la sélection (`DraggedEntry::more`,
  fantôme « N items »), clic droit › Move to aussi ; `move_entries` / `move_contacts` en un
  Ctrl+Z. (7) Recherche du Vault et des Contacts : plus de sélection automatique, Entrée ouvre
  le premier trouvé. (8) Settings › Server : carte SMS retirée (`[sms]` du fichier marche
  toujours). (9) Mac, Accessibilité « autorisée mais pas détectée » : `macos_ax::working` ne
  prend plus que `kAXErrorAPIDisabled` pour un refus (une réponse « occupé » faisait croire à un
  refus) ; Allow, l'interrupteur et chaque démarrage où elle ne marche pas lancent
  `watch_accessibility` (3 s, 5 min) ; le remplissage éteint par Cleis (`Autofill::ax_off`) se
  rallume seul ; au bout de 5 min, message : retirer Cleis avec −, l'ajouter, redémarrer
  (autorisation d'un autre build, signature ad hoc). (10) Library : une page créée dans une page
  n'est plus « Linked from » sa page parente, et une page faite par le « + » de l'arbre ou le
  clic droit n'est plus liée dans le texte de sa parente (« / » › Page garde son lien là où « / »
  a été tapé). Vérifié sans changement : contacts Outlook jamais
  lus (seulement les agendas) ; adhésions des organisations suivies avec le coffre ; menu (+)
  People (membres d'abord, contacts pour un événement seulement, D-184).
- **D-193 (03/12/2026) — maquettes 58 validées : invitation, appareils, groupes (0.3.7).**
  Canevas « Cleis — maquettes », page 58. Invitation : espaces en cases (tous sauf réservés par
  défaut, All / None), groupes, validité 1 jour / 7 / 30 / sans expiration (une seule fois,
  révocable). « Add a device… » : un code pour un membre existant, sur un autre ordinateur
  (même rôle, mêmes espaces) ; créé par un admin pour un membre, ou par le membre lui-même à
  partir du rôle Member (pas Read only ni Intern). Groupes gérés par les admins dans Settings ›
  Members (section Groups, fenêtre du groupe) ; Calendar › People garde les groupes à cocher,
  « Groups in Settings › » pour les admins seulement ; le serveur refusera les groupes écrits par
  d'autres. Demande au serveur plusieurs clés par membre (connexion, clés d'espaces, clés admin).
  L'utilisateur veut la 0.3.7 avec ces maquettes (pas de build sans elles). Fait :
  serveur `member_keys` (un code d'appareil, `/v1/invites/device`, ajoute la clé d'un autre
  ordinateur au membre ; la session garde sa clé ; clés d'espaces, d'admin et de Super Admin
  enveloppées par ordinateur dans `key_access` / `key_admin` / `key_super`, en attente jusqu'à
  ce qu'une appli les enveloppe ; rechiffrement, accès retiré, changement de rôle et retrait les
  effacent). Pas pour un dossier partagé (refusé). Validité des codes (`days`, `forever`,
  `NO_EXPIRY`), groupes d'une invitation (`join_groups`, appliqués par l'appli d'un admin puis
  `/v1/members/groups-done`). Enregistrements `group` réservés à Manage. Appli : `org_people.rs`
  (fenêtre Add a device, section et fenêtre Groups, groupes de l'invitation), « Send by e-mail »
  par `mailto:` quand le serveur n'a pas envoyé. Essais `another_computer_of_a_member`
  (serveur), `member_adds_another_computer` (appli contre un vrai serveur),
  `groups_kept_in_settings`.
- **D-194 (03/12/2026) — derniers ajouts de la 0.3.7.** Toutes les icônes Cleis dans toutes les
  grilles (`ui::cleis_icons` : dossiers, espaces, types de contact, pages). Fichiers de la
  Library : cadre, contour et poignée à la taille de l'image (`Thumb::Image(img, ratio)`,
  `thumb_ratio`, `aspect_ratio`) ; seule l'image ouvre (pas la ligne) ; lecteur en fenêtre
  au-dessus de la page par défaut, à la largeur du fichier (taille lue dans l'en-tête de
  l'image ou de la page PDF, `size_of`), ajusté à la vue par défaut (`Viewer::zoom` = None),
  bouton Fit et curseur de zoom dessiné (`ZoomDrag`, 10 % à 400 %), ⤢ pour plein écran
  (`Viewer::full`), un clic à côté du document le ferme. Icône plein écran de la maquette
  (flèches vers l'extérieur, déjà `expand`) et sa réciproque `shrink` en plein écran ; le passage
  fenêtre ↔ plein écran s'anime (ressort GPUI, taille, coins, ombre), le lecteur s'ouvre en montant
  (fondu, 10 px) et se ferme en fondu (`Files::closing`). Temps de réaction des réglages de
  l'organisation : rôles redessinés aussitôt (il manquait le `notify`), retrait d'un membre et
  d'une invitation affichés avant la réponse du serveur (comme les changements de membre). Molette : les zones qui défilent de côté gardent leur axe
  (`restrict_scroll_to_axis`), Maj + molette fait défiler les tables de côté (`ui::table_x`).

- **D-195 (03/12/2026) — 0.3.8 : envoi d'e-mails retiré.** Demande de l'utilisateur (« retire
  complètement cette fonctionnalité ») : plus de carte E-mail dans Settings › Server, plus de
  codes de deuxième étape par e-mail, plus d'invitations ni de codes d'appareil envoyés par le
  serveur ; `lettre` retiré. Pourquoi : Microsoft 365 coupe par défaut l'authentification de base
  du SMTP fin décembre 2026 (OAuth seul ensuite) ; plutôt que d'ajouter OAuth, la fonction part.
  Ce qui reste : le bouton qui ouvre la messagerie de l'admin avec l'invitation écrite
  (`mailto`), l'adresse du membre (identité, Google / Microsoft). Compatibilité : `[smtp]` d'un
  ancien `cleis-server.toml` ignoré (et retiré à la prochaine écriture du fichier) ;
  `Method::Email` gardé pour relire une politique ou un facteur anciens, jamais proposé ni
  accepté ; un membre dont le facteur était l'e-mail entre sans deuxième étape et en choisit une
  autre si la politique l'exige ; `InviteReply::emailed` toujours faux. La carte « Sign-in with
  Google or Microsoft » reste (deuxième étape par le compte Google / Microsoft, sans e-mail).

- **D-196 (03/12/2026) — 0.3.8 : lecteur, droits du calendrier, petites corrections.** Lecteur :
  fenêtre aux proportions du fichier, entre 560 × 360 et 85 % de la vue (`POP_SHARE`,
  `POP_MIN`), taille fixe pendant le zoom ; image : molette = zoom autour du pointeur
  (`viewer_zoom_by`, centre de la scène `STAGE`), glisser = déplacement (`Viewer::pan`,
  `drag`) ; PDF, texte, tableur, Word : Ctrl / ⌘ + molette (`ctrl_zoom`), le zoom agrandit leur
  texte. Calendrier d'une organisation : supprimer réservé à l'auteur, aux membres assignés
  (tâche) et aux admins (`Perm::Manage`), `agenda_org::may_delete_work` (vérifié dans l'appli
  seulement : le serveur ne lit pas les enregistrements scellés). Fenêtre Google / Microsoft :
  Continue ignoré 700 ms après l'apparition (`CloudSignIn::shown`, sauf `no_shortcuts`) ; la
  cause exacte de l'ouverture immédiate signalée sur l'écran d'accueil n'a pas été reproduite
  (le code n'ouvre le navigateur qu'au clic sur Continue) : à revérifier sur la version de test.
  Icônes : modèles en icônes Cleis, bouton de largeur = flèches du plein écran, poignée d'un
  fichier en haut. SMS masqué dans Allowed methods sauf serveur qui l'a encore.

- **D-197 (04/12/2026) — 0.3.8 : maquettes 59 intégrées.** Validées le 03/12 au soir.
  Carte « Sign-in with a work account » compacte (Add ▾, champs en dialogue ; renommée à la
  demande de l'utilisateur). Formulaire du calendrier : My calendar ou l'organisation en tête
  (`CalendarPrefs::new_org`, mémorisé ; avec des membres, l'organisation où il ira), Private en
  bas à gauche. Un événement privé est publié dans le miroir (`MirrorItem::private`) et dessiné
  hachuré « Busy » avec la tête de l'auteur ; dans le calendrier d'une organisation,
  `agenda_org::veiled` le cache aux autres (affichage seulement : l'espace le garde). + New en
  deux parties (`last_new`), clic à côté = formulaire gardé (`kept_form`). Calendrier d'un compte
  renommé dans Cleis (`OutsideCal::rename`, `label()`). Messages au milieu de la barre du bas,
  « Ctrl+Z » devient Undo (`undo_here`). Merge & fix : adresses vérifiées (`email_check` du cœur,
  MX par `hickory-resolver` et le DNS du système, une question par domaine, hors fil de
  l'interface ; démo et essais sans réseau : `mail_stand_in`, `demo_answer`), Ignore gardé dans
  `Preferences::ignored_emails`. Lecteur : redimensionné par ses bords (`LibraryPrefs::
  viewer_size`), outils par type (pivoter et copier une image, page et impression d'un PDF,
  édition d'un texte ou d'un CSV : `store_file` + `purge_blobs` + `set_file`), Office par « Open
  with… » (l'appli du système, choix C de 59m). Image d'une page à gauche / centre / droite (vue
  `w:<px> a:l|c|r`, barre au survol, glisser de côté par tiers). Abonnements de l'organisation
  pour tous ou des groupes : enregistrement `osub` (`work::OrgSub`) dans l'espace calendrier,
  fondu dans les calendriers de chacun (`org_subs_follow`, `OutsideCal::org`, non retirable par
  le membre) ; un serveur doit être en 0.3.8 pour accepter la sorte `osub`. Synchronisation
  partagée (59g) : carte de Sync & backups qui liste les organisations en dossier partagé ou
  SFTP ; New shared sync et Join mènent à la page Organisation. Ce qui reste de 59g : OneDrive,
  Google Drive, NAS WebDAV et GitHub comme emplacements directs d'une organisation partagée (le
  `Store` de `folder_store` ne connaît que dossier et SFTP), « Shares » par type de données.
- **D-198 (04/12/2026) — 0.3.8 : maquettes 60 et demandes du 04/12.** Le serveur se met à jour
  lui-même (60a, approche B choisie par l'utilisateur) : `POST /v1/server-update` (Perm::Admins),
  `selfupdate.rs` lit la version sur GitHub, vérifie l'archive serveur par `SHA256SUMS`, en sort
  le fichier de la machine (QNAP : le paquet installé par un processus à part ; Linux et macOS :
  programme remplacé puis `exec` ; Windows : renommé à côté, service relancé par PowerShell) ;
  l'appli suit `GET /v1/server-update` puis `/v1/hello`. Un service systemd qui tourne sous un
  compte sans droit sur `/usr/local/bin` ne peut pas se remplacer : dit à l'admin (« update it
  over SSH »). Création (60b) : un seul choix « Another machine (SSH) », la machine regardée après
  une pause de saisie (`probe_ssh`), macOS (launchd, `/Library/Application Support/Cleis
  Server`) et Windows (OpenSSH, `%ProgramData%\CleisServer`, service) ajoutés à `nas.rs` ; binaire
  macOS dans l'archive (`macos-x64`, `macos-arm64`, fait par `mac-package.sh`, archive faite après
  les Mac dans `release.ps1`). 2FA « Per member » (`Policy::code_per_member`, `code_for`,
  `code_for_member` côté serveur) ; Members : colonnes « Require 2-step » et statut (On / To set
  up / Off), Export et Last sign-in masqués (`Preferences::member_columns`, bouton Columns).
  Menu Mac (`mac_menu.rs`, conventions macOS : Settings… ⌘,, Edit pour les boîtes de saisie).
  Ordre des onglets par défaut : Vault, Library, Calendar, Contacts, Health, Activity, Settings.
  Rejoindre : l'invitation lue 350 ms après la dernière lettre, seule la dernière réponse gardée
  (`JoinForm::asked`) — cause des ~30 s d'erreur signalées.
- **D-199 (04/12/2026) — 0.3.8 : dossier des données sur la machine (maquettes 61, validées).**
  Une fois la machine reconnue (création ou Move…), la ligne « Data folder » montre le dossier
  habituel (`Found::data` : QNAP `<volume par défaut>/.cleis-server`, Linux
  `/var/lib/cleis-server`, macOS `/Library/Application Support/Cleis Server`, Windows
  `%ProgramData%\CleisServer\data`, sans service `~/.cleis-server/data`), le disque et sa place
  libre ; « Change… » ouvre « Where its data goes » (`screens/data_place.rs`) : disques à gauche
  (`nas::disks`, `df -Pk` filtré, noms QNAP par les liens `/share/<nom>`, Windows `Get-PSDrive`),
  dossiers à droite (`nas::folders`, cachés exclus), New folder, renommer ou supprimer un dossier
  vide créé dans ce dialogue (`nas::change_folder`, avec les droits de l'installation) ; jamais
  de fichier montré ni modifié ; le haut d'un disque n'est pas accepté seul. Le dossier choisi
  passe à `nas::install(…, data, …)` ; QNAP : gardé dans `qpkg.conf` (`Data`) et relu par
  `CleisServer.sh` à chaque démarrage (une mise à jour du paquet le garde). Pourquoi : un NAS a
  plusieurs volumes (SSD, disques, USB) et l'utilisateur veut décider où vit l'organisation.
  En suspens : les dossiers créés ici et non utilisés restent sur la machine.
- **D-200 (04/12/2026) — 0.3.8 : un serveur joignable par plusieurs adresses (maquettes 62,
  validées ; option 2 choisie).** Cas réel : un NAS avec une carte 10 GbE et une
  carte 1 GbE, seule la seconde joignable par le VPN. Le serveur lit ses cartes
  (`addresses.rs`, crate `if-addrs` ; IPv4, ni boucle, ni lien local, ni pont virtuel ; vitesse
  par `/sys/class/net` sous Linux ; seulement les adresses écoutées si `listen` en nomme) et les
  donne dans `/v1/hello` (`Hello::addresses`, port pris de l'en-tête Host), moins celles que
  les admins éteignent, plus celles qu'ils ajoutent (`[addresses] off / added` de
  `cleis-server.toml`, `GET/POST /v1/addresses`, Perm::Admins). L'appli garde la liste dans la
  membership (`Membership::addresses`, et `mine` : ajoutées sur cet ordinateur) ; quand
  l'adresse en usage ne répond pas (`NetError::Unreachable`), `sync_job` essaie les autres
  (`answers_at`, 3 s, même épinglage) et continue sur la première qui répond, gardée ensuite
  en tête. Pastille « +N » de la ligne Address (états, Try now, Use first, Add an address…),
  carte Addresses pour les admins. Pourquoi : rejoindre et synchroniser depuis n'importe quel
  réseau sans réglage, le certificat garantissant que c'est le même serveur. En suspens : un
  serveur avant 0.3.8 ne donne rien (l'adresse tapée seule) ; IPv6 non donnée.
- **D-201 (04/12/2026) — 0.3.8 : verrouiller une partie de Cleis (maquettes 63, validées, règle 5
  précisée par l'utilisateur).** Settings › Account › Locking : « What locks » All of Cleis
  (comme avant) ou Some parts (`Preferences::lock_parts`, `locked_parts` : vault, library,
  contacts, calendar, les parties personnelles) ; « Lock button » : ces parties ou tout Cleis
  (`lock_button_all`). L'inactivité, le bouton, Ctrl+L et la zone de notification passent par
  `lock_by`. Une partie verrouillée sort des listes, des compteurs et de Health ; My vault, My
  Library et My contacts montrent la carte de déverrouillage (`screens/parts.rs`) à la place de
  leur contenu ; le calendrier personnel est retiré de la fenêtre (`stash_work`, relu à
  l'ouverture ; rien n'est publié ni lu des comptes pendant ce temps). La carte demande la méthode
  d'ouverture de Cleis (PIN par `open_pin`, mot de passe par une seconde ouverture du coffre,
  Windows Hello / Touch ID par `hello_check`, rien), hors du fil de l'interface. Quick Access
  et le remplissage gardent les éléments verrouillés avec un cadenas : un remplissage ou une copie
  demande la méthode (dialogue `part-dialog`), se fait, la partie reste verrouillée, et rien
  n'est redemandé pendant 1 minute (`fill_grace`). Les organisations gardent leur verrou (D-98).
  Pourquoi : garder l'appli et l'organisation à portée sans laisser le coffre perso ouvert.
  Limite : verrou d'affichage, le coffre reste ouvert en mémoire (seul All of Cleis efface les
  clés) ; les réglages du verrou sont refusés pendant le verrou, mais d'autres réglages (méthode
  d'ouverture) restent accessibles. En suspens : titres de pages personnelles visibles par la
  recherche et les mentions de la Library.

- **D-202 (07/12/2026) — 0.3.9 : fichiers dans Cleis (maquettes 64, validées).** HTML, Markdown,
  SVG s'ouvrent rendus (Preview / Code, Edit ; HTML et Markdown en deux volets à l'édition) ; tout
  texte s'ouvre dans la vue code (numéros, gouttière, couleurs, guides d'indentation) : l'éditeur
  de gpui-component avec son surligneur syntect (fonction `syntect` de gpui-kit, environ deux cents
  langages par two-face), types de texte étendus (.cfg, .conf, .env, Dockerfile…). PDF : texte
  sélectionnable et copié, recherche, pages. Word et PowerPoint : éditeur Cleis simple (texte,
  styles, tableaux, images ; diapositives à zones de texte et images), choix de l'utilisateur plutôt
  que les moteurs de WordCraft / DeckCraft (plus de 170 000 lignes). Vidéo et audio : lecteur Cleis
  avec ses contrôles par-dessus l'image ; décodage par le matériel (VideoToolbox sur Mac, image
  posée par l'élément `surface` de GPUI sans copie ; Media Foundation sur Windows, une copie par
  image), décodeurs Rust de craft-libs (MIT/Apache) en secours, son par symphonia + cpal, horloge
  du son ; pas de libmpv (LGPL et FFmpeg à construire, rendu logiciel lent). Liens et fichier mis
  dans une page par « / file » : Card par défaut, Thumbnail, Preview (fichier), Card, Text, Plain
  link (lien), choisis par le clic droit, la dernière option devient celle des suivants ; pas de
  bouton de bascule. Pas de crédits dans les réglages (les licences restent dans l'archive).
  Liens (64i, fait le 07/12) : la carte d'une page web (titre, description, image `og:image`,
  site) est lue au premier survol d'un lien ou à l'affichage d'un signet, gardée le temps de la
  session (`LibraryUi::web`, pas dans le coffre : rien d'une page lue n'est écrit) ; l'image se lit
  à 4 Mo au plus. L'aspect d'un signet est dans son `color` (`text`, `plain`, rien = carte), le
  dernier choisi dans `LibraryPrefs::link_show`.
  Word (64g, fait le 07/12) : `cleis_core::office` (parts du zip gardées telles quelles ; corps
  coupé en paragraphes et tableaux gardés en XML ; seul un paragraphe modifié est réécrit, ses
  propriétés de paragraphe et de caractère reprises, styles, listes, liens et images ajoutés au
  besoin). Page blanche dans les deux thèmes (maquette) : le texte de la boîte de saisie est
  coloré par une décoration, le curseur de toutes les boîtes prend l'accent (`theme.rs`,
  `col.caret = t.primary`), visible sur une page blanche comme sur les surfaces de l'appli.
  Pas encore : police et taille de caractère, suivi des modifications, .doc / .odt /
  .rtf (ouverts par Open with…), versions gardées à chaque enregistrement.
  PowerPoint (64h, fait le 07/12) : `cleis_core::office::pptx` (diapositives gardées en XML ;
  dispositions, masques, thème, styles de texte et fonds lus pour le dessin ; texte, place,
  formes, images, tableaux, diapositives ajoutées / copiées / masquées / déplacées / ôtées) ;
  `screens/slide_view.rs`. Présenter : couche sur toute la fenêtre. Pas encore : formes autres
  que rectangles, ellipses et rectangles arrondis (dessinées comme leur boîte), groupes
  modifiables (dessinés, pas déplacés), page de notes créée pour une diapositive qui n'en a pas
  (il faudrait un masque de notes), animations et transitions (ignorées, gardées dans le
  fichier), styles de tableau du fichier (dessinés en Medium Style 2).
  Vidéo et audio (64d, 64e, fait le 07/12) : crate `cleis-media` (`Player` : fils `cleis-video`
  et `cleis-sound`, six images d'avance, 0,3 s de son ; horloge du son joué quand il y a une
  sortie, sinon le temps écoulé, `Clock::Manual` pour les essais et la démo). Conteneurs MP4 /
  MOV / MKV / WebM par `craft-media`, images par `craft-video` (H.264, HEVC, VP9, AV1, fils et
  mode « draft »), son par `craft-audio` (symphonia : AAC, MP3, FLAC, Vorbis, ALAC, WAV) et
  `cpal` (Windows, macOS ; pas de son sous Linux, seule la CI y tourne). Conversion YUV → BGRA en
  virgule fixe (BT.709 / 601, plages limitée et pleine), image réduite à la largeur affichée.
  Fichier gardé déchiffré en mémoire (1 Gio au plus). Vitesse : rééchantillonnage linéaire, le
  ton monte avec la vitesse (pas d'étirement du temps). Sous-titres : .srt / .vtt du même nom
  dans le dossier. Un son qui joue continue dans la barre d'état quand le lecteur se ferme ou
  montre un autre fichier (`Files::playing`, redessiné deux fois par seconde) ; un film s'arrête.
  Aperçu d'un film : son image à un dixième de sa durée, marquée d'un rond ▶. ← / → avancent de
  5 s dans le lecteur (les flèches autour de la fenêtre changent de fichier).
  Pas encore : décodage par le matériel (VideoToolbox, Media Foundation) décidé plus haut, à
  faire et à essayer sur le PC et l'iMac ; le décodage est logiciel partout pour l'instant.
- **D-203 (07/12/2026, maquettes 65 validées, précisions de 03:22 et 03:32) — calendrier
  perso et organisation.** Dans une organisation, un événement ou une tâche s'écrit dans
  l'organisation montrée et apparaît chez chaque personne concernée (comme les invitations de
  Google) ; plus de choix de calendrier ni de nom d'organisation en tête du formulaire, plus de
  version agrandie (les notes y sont toujours). Seulement quand My calendar est montré seul (65b),
  un nouvel élément s'écrit dans My calendar, partagé selon « My calendar on other screens ».
  Private : écrit dans My calendar, l'organisation ne reçoit qu'un bloc Busy. Un clic sur le nom
  d'un calendrier (My calendar, Team, une personne, un agenda de compte ou un lien) le montre
  seul, un second clic ou Échap montre tout ; la case seule coche ou décoche (`Solo`,
  `calendar_solo`). Menu de date du formulaire : plus de +1 month / +1 year ; une tâche a End
  date (premier jour puis dernier, comme Notion), gardé dans `Task::end_day`.
- **D-204 (07/12/2026) — revue des animations (0.3.9).** Menus, dialogues, choix exclusifs,
  interrupteurs, cases, panneaux et sections étaient déjà animés (D-156, D-161, D-169, D-183,
  D-190) ; vérifié par un relevé de chaque `menu_box`, `dialog_box` et `scrim` jusqu'à son
  appelant. Manquaient, et sont faits : lecteur — un autre fichier glisse depuis son côté
  (`Files::came`), le contenu lu apparaît en fondu, l'anneau de la bande glisse jusqu'au fichier
  montré ; affichage d'un dossier (Preview, Thumbnails, Cards, List) et « Show as » d'un fichier
  en fondu ; vue code : Code / Split / Preview en fondu ; Word et PowerPoint : la barre d'Edit
  descend en place ; diapositive et présentation en fondu ; lecteur audio / vidéo : commandes en
  fondu à l'aller comme au retour, sous-titre qui glisse au-dessus d'elles, listes des réglages
  et petit lecteur de la barre d'état en fondu ; carte d'un lien qui tombe en place ; calendrier :
  un calendrier montré seul, coché ou décoché, les week-ends : les jours passent en fondu.
  Pas animé exprès : survols, sélection de texte, curseurs, valeurs qui changent en continu
  (temps, forme d'onde).
- **D-205 (07/12/2026, demandes de 10:12 à 10:30, sans maquette à la demande de
  l'utilisateur) — bande du lecteur, défilement, dossiers médias d'une page.**
  Bande de fichiers du lecteur (tous les fichiers) : tous les fichiers du dossier (200 autour de
  celui montré), défilée par la molette (jamais ce qui est derrière), le fichier montré amené à
  la vue en glissant. Languette sur son bord haut : la masquer ; réglage gardé
  (`LibraryPrefs::no_strip`, montrée par défaut). Masquée : la flèche apparaît quand le pointeur
  vient en bas de la fenêtre et la remet pour de bon ; une seconde de plus en bas, la bande
  passe par-dessus le fichier le temps de choisir (sa languette la garde) et repart quand le
  pointeur la quitte (250 ms). Hauteur animée lue au dessin (`Glide`, `StripUi`) : la fenêtre
  et le fichier suivent. Molette dans une zone qui défile dans une page (dossier média) : la
  zone d'abord, la page une fois la zone au bout (`ui::scroll_first` ; GPUI fait défiler les
  deux à la fois sinon). Dossier média d'une page : boutons Nouveau dossier et Téléverser un
  dossier (sous-dossiers compris) dans le dossier parcouru ; un dossier apporté dans un
  dossier média en est un aussi. Un dossier média d'une page suit son bloc : bloc supprimé →
  dossier à la corbeille (Ctrl+Z le rend), vidée → fichiers et contenu effacés ; supprimé
  ailleurs (menu de sa page, corbeille) → les blocs Folder / File qui le montrent partent avec
  lui, restauré → bloc remis en fin de page. Arbre de la Library : un dossier média s'y montre
  sans son contenu ; celui qu'une page montre n'y est pas (il est à la page). Choix fait : le
  dossier supprimé avec son bloc va à la corbeille de la Library plutôt qu'être effacé aussitôt
  (Ctrl+Z, restauration) ; il n'apparaît plus dans l'arbre.
- **D-206 (07/12/2026, demande de 10:42) — calendrier montré seul, élément de l'organisation
  où je suis.** Remplace en partie D-203 : My calendar seul montre aussi les événements et tâches
  de l'organisation où je figure (auteur, invité, tâche à faire) ; Team seul montre tout le
  calendrier de l'organisation affiché (pas seulement les événements « Team »). Avant, un
  événement d'organisation avec moi et un collègue disparaissait des deux. La version du serveur
  n'y était pour rien : le filtre est dans l'appli (`agenda::in_solo`).
- **D-207 (07/12/2026, demande de 11:25) — propriétaire d'un espace réservé.** Remplace en partie
  D-61. Le Super Admin qui crée (ou réserve) un espace réservé en est le propriétaire
  (`spaces.owner`) : lui seul en change les membres, les autres Super Admins compris ; un autre
  Super Admin ne peut ni s'y ajouter, ni le libérer, le renommer ou le supprimer. Quand le
  propriétaire part (retiré de l'organisation, plus Super Admin, transfert du rôle, ou sorti de
  l'espace), l'espace n'a plus de propriétaire : tous les Super Admins retrouvent les droits et
  le contenu, par une copie de la clé de l'espace scellée pour la clé Super Admin
  (`spaces.super_wrapped`, envoyée par tout détenteur de la clé, `/v1/spaces/escrow`), que le
  serveur ne donne qu'aux Super Admins et seulement quand l'espace est sans propriétaire ;
  re-chiffrer l'espace efface cette copie (la suivante est renvoyée). Hiérarchie : un Admin ne
  change jamais les espaces d'un Super Admin ; un Super Admin garde tous les droits sur un espace
  créé par un Admin ; un Admin ne réserve toujours pas. Interface (Spaces › membres) : la case
  Access montre l'accès réel (les administrateurs ne sont cochés d'office que pour un espace
  Standard, qu'ils ouvrent par la clé d'organisation) — c'était le bogue : des Super Admins
  cochés sans la clé ; étiquette « Owner ». Les espaces réservés d'avant ont pour propriétaire
  celui qui se les est donnés à la création.
- **D-208 (07/12/2026, demande de 11:25) — effacer les données Cleis d'une place.** Menu « … »
  de chaque place (Settings › Sync, principale ou copie) : Erase Cleis data there, après
  confirmation. Efface la copie du coffre, les morceaux des fichiers de la Library listés par
  cette copie (`files_apart`, lu sans déchiffrer : `cleis_store::pieces_listed`) et la clé du
  compte gardée là ; GitHub : l'historique de la branche est ramené au dernier commit (`prune`
  1). Puis la place est déconnectée ; le coffre de cet ordinateur reste. Un autre ordinateur
  encore relié à la place y réécrira à sa prochaine synchronisation.
- **D-209 (07/12/2026, demande de 12:28) — dossiers de Cleis sans le nom de l'éditeur.** Windows :
  `%APPDATA%\Cleis` (coffre, fichiers à côté, sauvegardes, `appearance.json`) et
  `%LOCALAPPDATA%\Cleis` (verrou de la copie en cours) ; Mac : `~/Library/Application
  Support/Cleis`. Avant : `%APPDATA%\matv-studio\Cleis\data` (+ `config`) et
  `~/Library/Application Support/com.matv-studio.Cleis`. Linux inchangé. Le premier démarrage de
  la 0.3.9 (`folders::start`, avant le choix du coffre) : une 0.3.8 encore ouverte est priée de
  quitter (sinon montrée, et la 0.3.9 s'arrête) ; si le nouveau dossier n'a pas de coffre, tout
  l'ancien y est déplacé (renommé sur le même disque, sinon copié avec comparaison SHA-256 puis
  l'original effacé). Contrôle intégré : `PRAGMA quick_check` du coffre avant et après, chaque
  fichier présent à sa taille ; au moindre écart tout revient et Cleis ouvre le coffre à
  l'ancienne place (message à l'ouverture, `migration.log` dans le nouveau dossier). Les chemins
  des copies locales des places (`.sync.json`) suivent. Un serveur hébergé sur l'ordinateur
  (`server*`, avec `server.db`) reste où il est : un service système peut le servir depuis ce
  chemin ; l'ancien dossier ne garde alors que lui, sinon il est retiré.
- **D-210 (07/12/2026, demande de 12:30) — retirer un groupe de Calendar › People** par sa croix
  au survol, comme une personne ; le groupe lui-même reste (Settings › Members).
- **D-211 (07/12/2026, demande de 12:59) — emplacement du coffre au choix.** Premier lancement :
  sous l'ouverture, « Vault location » Default / Choose… (dialogue de dossier du système, chemin
  montré dessous) avant Create vault. Ensuite : Settings › Sync & backups › This computer, le
  chemin du coffre et Move… (dossier, question, puis Cleis redémarre par `--restarted` et
  déplace au démarrage le coffre, ses fichiers `vault.cleis.*` et `backups`, avec le contrôle de
  D-209 et retour en arrière au moindre écart). L'emplacement est noté dans
  `<dossier de Cleis>/location.json` (`vault`, `move_to`) ; l'apparence et un serveur hébergé
  restent dans le dossier de Cleis. Fait sans maquette, à la demande (« ajout sommaire »), et
  sans attendre la CI.
- **D-212 (07/12/2026, demande de 14:28) — calendrier : doublons, cartes qui tremblent, tâches
  de l'équipe, calendriers éteints, Team Planning.** Une même réunion n'est montrée qu'une fois :
  publiée une fois par son auteur (`work::mirror` dédoublonne), une fois pour plusieurs
  collègues (titre, jour, heure), pas du tout quand j'y suis aussi (ma copie suffit), et une fois
  quand elle est dans plusieurs de mes calendriers Outlook / Google. Les cartes d'un jour ont
  des clés uniques (deux cartes de même clé faisaient trembler la colonne : `Flip` les
  replaçait à chaque image). My Tasks de la vue Team liste aussi les tâches des personnes et
  groupes montrés (`MirrorItem::task`, lecture seule, avec leur visage). Settings › Calendar :
  l'interrupteur dit si un calendrier sert dans Cleis (`OutsideCal::used`) ; éteint, il n'est
  plus dans la barre latérale (la case de la barre reste « montré / caché »). Le calendrier de
  l'organisation s'appelle Team Planning.
- **D-213 (07/12/2026, maquette 66b validée à 14:59, revue à 15:20) — heures de Week et Day,
  filtre.** Week et Day peuvent montrer les heures comme Teams (48 px l'heure, gouttière des
  heures, matin montré d'abord) : une carte horaire est à son heure et aussi haute qu'elle dure
  (colonnes côte à côte quand elles se chevauchent), une poignée en bas change sa fin, un
  glisser la pose à un quart d'heure ; ce qui n'a pas d'heure (tâche du jour, journée entière)
  est dans une bande au-dessus, toujours là (on y lâche une carte pour lui ôter son heure).
  Balayer des heures ouvre un menu « New event · 09:00–11:00 / New task · 2h » ; double clic :
  un événement d'une heure. Le filtre (icône de la barre, ouvert au survol, fermé quand la
  souris le quitte) remplace l'interrupteur Weekends : Display weekends, Display hours (Week et
  Day seulement), Tasks. **Heures éteintes par défaut** (`CalendarPrefs::hours`, 15:20) ; les
  boutons des deux panneaux restent dans la barre (pas de case dans le filtre, 15:20). Tasks
  décoché : plus aucune tâche dans les jours, les miennes ni celles des collègues (vue Team
  comprise ; la charge de la vue Team les compte encore), le panneau My Tasks inchangé.
- **D-214 (07/12/2026, maquettes 66a et 66d validées à 14:59) — pas de calendrier local
  d'office.** Un coffre neuf n'a pas de My calendar (`CalendarPrefs::no_local`, mis à la
  création ; les coffres existants gardent le leur). Sans calendrier du tout (ni local, ni
  organisation, ni compte), la zone des jours est vide sur le fond du calendrier : « No calendar
  yet », Create a local calendar, Connect a calendar (Microsoft, Google, lien) ; petits boutons
  neutres, couleur au survol seulement. New est grisé tant qu'il n'y a nulle part où écrire ;
  sans local ni organisation, un nouvel événement va au premier calendrier de compte qui en
  accepte (une tâche demande un calendrier local ou une organisation). Barre latérale : « + »
  de Calendars et clic droit sur un endroit vide → New local calendar (s'il n'y en a pas),
  Connect an account ▸, Subscribe to a link…, Show a colleague or a group…, Show all calendars,
  Calendar settings. My calendar a son menu (Show it alone, What members see…, Delete My
  calendar… demandé d'abord) : ses événements et tâches sont effacés pour de bon, les comptes et
  Team Planning restent (pas de Ctrl+Z : confirmé). Le menu « Groups… » de la maquette est fondu
  dans « Show a colleague or a group… » (le même sélecteur).
- **D-215 (07/12/2026, maquette 66c validée) — changer le calendrier d'une carte.** Clic droit
  sur une carte › Calendar ▸ : « Move to » My calendar, la Team Planning de chaque organisation,
  puis, pour un événement, les calendriers des comptes où Cleis peut écrire, rangés par compte
  avec leur couleur (coche sur le calendrier actuel). Déplacé, il est refait là avec un nouvel id
  et effacé d'où il venait (un événement de compte y est supprimé aussi, par `trash_events`) ;
  les cartes choisies avec lui suivent ; un Ctrl+Z remet tout. Une tâche ne va pas dans un
  calendrier de compte (66e décidera). Pas proposé pour un événement en lecture seule ni à qui
  ne peut pas le supprimer.
- **D-216 (07/12/2026, maquette 66e validée) — tâches vers Outlook / Google, par calendrier.**
  Settings › Calendar : une case Tasks sur chaque calendrier de compte où Cleis écrit, décochée
  d'office. Mes tâches datées (pas celles d'un calendrier d'organisation) partent vers un seul
  calendrier : celui de « New events go to » s'il est coché, sinon le premier coché. Chacune y est
  écrite en événement à son heure et sa durée (journée entière sans heure), « ✓ titre » une fois
  faite ; sa copie est notée dans `Task::outside` et n'est pas relue comme un événement.
  Décochée, une copie est retirée du calendrier ; une tâche supprimée l'est là-bas aussi
  (`task_copy_gone`, par `trash_events`). Une tâche répétée n'envoie que son jour. En suspens :
  un Ctrl+Z après suppression remet la tâche avec l'id d'une copie déjà effacée (non recréée).
- **D-217 (07/12/2026, question de 15:54) — événements privés des comptes ; recherche centrée.**
  Privé s'écrit `sensitivity: private` (Graph) et `visibility: private` (Google), lu aussi
  désormais (`CLASS` pour un lien) ; l'empreinte d'un événement compte « privé » (ajouté
  seulement quand il l'est : les empreintes déjà envoyées ne changent pas), donc le cocher dans
  Cleis part vers le compte. Les droits sont ceux du compte (délégués et partages ne voient que
  libre/occupé). Barre du calendrier : la recherche au milieu (deux côtés de même largeur), plus
  étroite si besoin ; quand même 130 px n'y tiennent pas, elle suit les flèches.
- **D-218 (07/12/2026, maquette 66f validée, revue à 14:59) — contacts d'un compte, lus une
  fois.** La boîte de connexion Microsoft / Google a « Import my contacts » (décochée ; « too » retiré à 16:21, comme de Connect my calendar) : la
  portée en lecture seule (`Contacts.Read`, `contacts.readonly`) est demandée sur la même page ; une
  fois le coffre ouvert, toutes les pages de contacts (Graph `/me/contacts`, People API
  `people/me/connections`) sont lues, passées en vCard (`cleis_core::account_contacts`) et
  ajoutées à My contacts comme un import (déjà là : laissés de côté ; un Ctrl+Z). Pas de
  synchronisation : rien n'est réécrit dans le compte (demande de 14:59, « pour éviter les
  bugs ») ; pas de groupe à part. Pas avec le choix de dossier de Google Drive (accès seul). En
  suspens : la même case depuis Calendar › Connect an account et Settings › Accounts ; la portée
  contacts à ajouter à l'application Microsoft et à l'écran de consentement Google.
- **D-219 (07/12/2026, retour de 16:18, choix de 16:3x : « Rendu fidèle par WebView ») —
  pages HTML montrées telles quelles.** Le lecteur de la Library montre une page HTML par la vue
  web du système (WebView2 sous Windows, WKWebView sur Mac ; crate `cleis-webview`, `wry` 0.55 :
  la 0.58 tire gtk 0.19, qui heurte le gtk 0.18 de `tray-icon` dans le verrou). Styles et scripts
  s'exécutent ; la page est donnée en texte (aucun accès aux fichiers de l'ordinateur), sans
  pont vers Cleis ni outils de développement ; un lien suivi ou une fenêtre demandée part dans le
  navigateur (http, https, mailto seulement). La vue web suit la zone du lecteur à chaque dessin
  et se cache sous un menu ou un dialogue (elle est toujours au-dessus du dessin de la fenêtre).
  Sans vue web (Linux, page de plus de 1,5 Mo, échec à la création), Cleis dessine la page
  lui-même : en-tête, styles et scripts laissés de côté (`code::html_for_preview`), et une ligne
  « Its scripts do not run here · Open in the browser ». Dans une page, l'aperçu d'un fichier
  HTML ou Markdown (Show as › Preview) montre ce rendu dans une fenêtre de 320 px ; un clic
  l'ouvre. À vérifier sur Windows et Mac (non essayable ici) : placement, DPI, focus clavier
  (Échap n'arrive pas à Cleis quand la page a le focus).
- **D-220 (07/12/2026, demande de 15:37) — photo d'un membre posée par un administrateur.**
  Settings › Members, clic droit (ou « ⋯ ») sur un membre : Set a photo… (fichier image, carré
  centré de 96 px, comme le profil) et Remove the photo. `MemberChange::photo`, gardée par le
  serveur sous `photo:<membre>` comme celle que le membre pose lui-même ; même hiérarchie que les
  rôles : un Admin ne change pas celle d'un administrateur, un Super Admin oui. Ajout à un menu
  existant, sans maquette (demandé tel quel). Un serveur plus ancien ignore la photo.
- **D-221 (07/12/2026, choix de 17:30) — CI Windows sur le PC de l'utilisateur.** Le job
  `test` Windows de `ci.yml` tourne sur un runner auto-hébergé (étiquettes
  `self-hosted, Windows, X64`, service sous le compte `matv` qui a Rust et MSVC) : sa compilation
  reste d'une fois à l'autre (le job hébergé prenait ~21 min, plus à chaque nouvelle dépendance).
  Linux, lint, audit restent chez GitHub. Sûreté : le dépôt est public, mais ce workflow ne se
  déclenche que sur une poussée vers `main` et à la main ; mais une pull request venue d'un fork
  peut apporter son propre workflow (`on: pull_request`, lu dans la PR) : le dépôt doit exiger
  l'approbation de tous les contributeurs externes (Settings › Actions › General). Branches : le
  runner n'a pas de réglage par branche (les groupes à « workflows choisis » n'existent que dans
  une organisation ; `matv-studio` est un compte personnel) ; un ruleset « Restrict creations »
  sur toutes les branches sauf `main` empêche d'en créer (demande de 17:30). Le PC doit être allumé et le service lancé pour que
  `main` passe au vert. `rust-cache` seulement sur les machines de GitHub.
- **D-222 (07/12/2026) — Vue web hors du dessin, journal des plantages.** Cleis s'arrêtait à la
  première ouverture d'une page HTML sous Windows (0xc0000409, `ucrtbase`) : WebView2 attend son
  contrôleur en faisant tourner les messages de la fenêtre (`webview2_com::wait_with_pump`), donc
  GPUI redessinait la fenêtre depuis son propre dessin. La page est faite par une tâche, sans
  rien d'emprunté (`Files::web_making`, `cleis_webview::Parent` : la poignée gardée comme donnée,
  seule ligne `unsafe` du crate). Toute panique est écrite dans `crash.log` du dossier local
  (message, endroit, pile ; dix dernières), une version Windows n'ayant pas de console.
- **D-223 (07/12/2026, demande de l'utilisateur) — Un seul rôle d'administration.** Le Super Admin
  s'affiche « Admin » (`Role::label`) ; l'ancien rôle Admin reste dans la liste du serveur
  (`valid_roles`, compatibilité) mais n'est plus proposé (`Role::offered`) ; ses membres sont
  passés Super Admin par le premier Super Admin qui ouvre l'organisation
  (`org::promote_old_admins`, comme « Make Admin » : la clé Super Admin suit le chemin habituel).
  Plus de « Transfer » (Make Admin, puis changer son propre rôle). Les messages du serveur disent
  « Admin ». Les espaces réservés : « son propriétaire » (D-207).
- **D-224 (07/12/2026, demande de l'utilisateur) — Réglages par défaut.** Verrouillage : Tabs (ex
  « Some parts », bouton « These parts » → « Tabs ») ; effacement après collage allumé (perso et
  politique de l'organisation) ; effacement après copie à 30 s (déjà) ; Start in sans All items ni
  Favorites (la valeur « all » reste celle de départ et s'affiche My vault). Lecteur : la lecture
  s'arrête en changeant de fichier ou en fermant (fin du son continué dans la barre du bas,
  maquette 64e) ; zone de la bande 23 px au lieu de 56. Library : un dossier médias montré par
  une page apparaît dans l'arbre (sans son contenu) ; Toggle : Entrée = ligne dans le toggle, Tab
  sur cette ligne = toggle dedans, Maj+Entrée = toggle suivant ; Tab après Entrée dans une liste à
  puces / numérotée / de cases = sous-liste (`BlockKind::is_list`, `indent`) ; Callout sans emoji
  (un visage pâle au survol en choisit un). Calendrier : clés des cartes comptées sur la semaine /
  le mois (un rendez-vous répété gardait la même clé chaque jour : les cartes sautaient), Team :
  jour dans la clé d'un événement répété ou de plusieurs jours ; filtre Events
  (`CalendarPrefs::no_events`). Flèches haut / bas (`arrowU`, `arrowD`) pour Move up / down.
- **D-225 (07/12/2026, demande de l'utilisateur) — Réglages synchronisés réglage par réglage ;
  autofill entre les comptes d'un client.** Les préférences étaient une seule valeur : celle
  écrite en dernier gagnait entière à la synchronisation (un réglage changé sur l'autre ordinateur
  se perdait). `Preferences::stamps` (date de chaque réglage changé, posée par
  `Vault::set_preferences`, qui prend maintenant `&mut`), `Preferences::merged` à chaque
  rechargement après synchronisation (`sync::reload`) : chaque réglage vient de l'ordinateur qui
  l'a changé en dernier ; `put_preferences` garde les dates. Le profil part aussi vers
  l'organisation sans e-mail (optionnel depuis le 27/11) et repart quand il arrive d'un autre
  ordinateur (`profile_sent` remis à faux). Fill best match : plusieurs comptes pour le client ou
  le site (lié, enregistré pour l'adresse, même site, nom du site) ouvrent Quick Access, les
  suggérés en tête (`autofill::best`), même quand l'un est lié ou enregistré pour l'adresse exacte.
- **D-226 (08/12/2026, demandes de l'utilisateur) — Library : sélection, tableaux, suppression.**
  Turn into et Color agissent sur tous les blocs sélectionnés quand le menu est ouvert sur l'un
  d'eux (`menu_blocks`, un Ctrl+Z). « / › Linked table » retiré (un tableau se glisse dans la
  page) ; « / › Table with columns » (`Template::Table`, `Pick::Table`) fait un tableau à soi :
  un nom, une case Done, des notes, colonnes ajoutées ensuite. Un élément mis à la corbeille depuis
  l'arbre quitte aussi les pages qui le montrent, tableaux compris et à toute profondeur
  (`every_block`) ; restauré, le tableau propre d'une page y revient. Le filtre des tableaux est
  dessiné comme celui du Vault (titre par colonne, une ligne et une case par valeur).
- **D-227 (08/12/2026, demande de l'utilisateur) — Tableau dans une page : toute sa barre ; vues
  supprimées au clic droit.** Un tableau montré dans une page (`lib_table::embedded`) porte la
  barre du tableau (`toolbar` : vues, verrou, filtre, recherche, colonnes, New) ; la vue montrée
  est celle choisie pour le tableau (`prefs.library.views`), sinon celle du bloc. Clic droit sur
  un onglet de vue : Rename, Delete view (`LibTableUi::view_ctx`, `delete_view` ; la dernière vue
  reste).
- **D-228 (08/12/2026, demande de l'utilisateur) — Tableaux à la largeur donnée.** Les colonnes
  d'un tableau (page du tableau ou tableau dans une page) s'étirent pour remplir la largeur
  mesurée au dessin (`TableUi::fit`, `measure_fit`, `stretch`), jamais en dessous de leur largeur
  propre (sinon défilement de côté comme avant) ni pendant qu'on en élargit une. Un tableau simple
  (Grid) s'étire de même dans une page en pleine largeur (`LibraryUi::grid_fit`).
- **D-229 (08/12/2026, demande de l'utilisateur) — Suppr / Retour arrière dans l'arbre ; heures
  balayées par heure entière.** Une page ou un élément choisi dans l'arbre de la Library part à la
  corbeille par Suppr ou Retour arrière (`LibraryUi::tree_aimed`, posé par le clic sur la ligne,
  qui donne le clavier à `main_focus` ; retiré par un clic dans la page ou l'ouverture d'un bloc,
  où ces touches restent aux blocs). Week / Day : un balayage couvre les heures entières sous
  ses deux bouts (`agenda::swept`), un double clic fait l'événement de l'heure sous le pointeur ;
  les cases des heures choisies sont teintées sous les cartes (`hour-lit-<jour>-<heure>`), plus
  de boîte dessinée par-dessus.
- **D-230 (08/12/2026, demandes de l'utilisateur) — Clavier et menus des blocs, tableau avancé,
  ouverture en mode Tabs, calendrier.**
  - Blocs : Maj+Entrée dans une ligne écrite dans un toggle sort du toggle et fait le toggle
    suivant (`owner_toggle`) ; un sous-élément de liste vide + Entrée remonte d'un niveau, toujours
    élément de liste (plus d'impasse après Tab). Un clic droit n'importe où sur un bloc (tableau,
    image, marges), choisi ou non, ouvre le menu du bloc, jamais celui de la page ; une partie qui
    a son menu (cellule, ligne, vue) le garde.
  - Un tableau ou un dossier fait dans une page suit son bloc à la corbeille et en revient par
    Ctrl+Z (`shows_own`, `folders_follow`) ; `lib_undo` relève les blocs montrés avant le pas
    (après, rien ne différait) ; `made_follow` regarde tout bloc qui montre l'élément.
  - Ctrl+Z : une page faite depuis l'arbre ou New page naît « à la corbeille » puis en sort par un
    pas à elle (comme une ligne, D-184) ; dans la case du nom d'une colonne, d'une vue ou d'une
    option juste ouverte et non changée, Ctrl+Z ferme la case et défait (`rename_initial`).
  - « Table with columns » devient « Advanced table » (modèle et « / ») ; Done en première colonne.
  - Mode Tabs (choix de l'utilisateur, contrepartie expliquée) : Cleis s'ouvre au lancement sans
    rien demander, les onglets cochés verrouillés ; une clé de démarrage scelle les secrets du
    compte pour le compte Windows / le trousseau (`opening::keep_start`, `open_start`,
    `start_sealed` / `start_key` dans `<coffre>.unlock`), gardée par un changement de méthode,
    retirée quand le mode Tabs s'éteint. Tout Cleis : la demande au lancement reste.
  - Calendrier : barre de couleur des cartes et coins de la scène dessinés à la forme arrondie
    (`ui::left_bar`, `ui::corner_caps` : GPUI ne coupe ses enfants qu'en rectangle) ; « + » au
    survol d'une case d'heure (`hour-add-<jour>-<heure>`). Vue Team : tâches seulement
    (`TEAM_EVENTS`), une personne décochée dans People n'y est plus.
  - En suspens : panneau de droite décalé après passage en Team puis plein écran (non reproduit
    sous Linux).
- **D-231 (08/12/2026, maquettes 67a à 67d validées) — Onglets verrouillés par l'organisation ;
  journal de la mise à jour du serveur.**
  - Security policy regroupée : Locking {organisation} (Ask to unlock, Unlock with, What locks :
    All of the organization / Tabs, cases Vault, Library, Contacts, Calendar, Offline access en
    dernier), puis Signing in, Passwords, Autofill, Log. `AccessRule::tabs` + `LockParts`
    (défaut : tout sauf Contacts) ; `AccessRule::locks(partie)`. Pourquoi : même logique que le
    verrouillage par onglets des réglages privés (D-201, D-224).
  - Appli : `Local::lock_parts` (copie de la règle, sans réseau) ; `OrgSession::closes(partie)` ;
    `Session::hides` passe par lui pour un espace d'organisation. Un élément d'une partie non
    verrouillée reste visible tant que l'accès n'est pas ouvert. Library et Calendar : une ligne
    d'organisation verrouillée montre le cadenas ; son clic pose `Session::org_card` et la page
    montre la carte d'accès (`org::pin_shown`).
  - Mise à jour du serveur : le serveur garde un journal (`Status::log`, heures, sortie de
    l'installateur QNAP suivie jusqu'à `CLEIS-EXIT`, échec si l'installateur finit sans
    redémarrage) ; l'appli ouvre un volet en bas de la page Server (`srv-update-panel` : étapes,
    journal, Copy, Hide / Close), suivi chaque seconde, 10 min au plus. L'étiquette d'état
    (Updating, Update available, Update failed, Up to date) rouvre le volet. Le serveur du NAS
    doit être mis en 0.4.0 une fois à la main pour en profiter.
- **D-232 (09/12/2026, maquettes 68a à 68g validées, demandes de l'utilisateur) — Remplir sans
  montrer Cleis ; menus des tableaux ; étiquettes ; retour à la ligne ; vues par mois.**
  - Remplissage avec Cleis verrouillé : Windows Hello / Touch ID seul (l'invite de Windows ramenée
    devant par F22, comme `HelloDialogForegrounder` de Chromium) ; PIN ou mot de passe dans une
    petite fenêtre (`screens/fill_unlock.rs`, `CleisApp::fill_popup`) : tout Cleis verrouillé
    (`Whole`, puis `resume_shortcut`) ou des onglets (`ask_part` : la carte des parties y est
    dessinée). La fenêtre dessine l'état de l'appli (`app.update` dans son rendu). Pourquoi :
    l'utilisateur ne veut plus voir Cleis passer devant l'appli à remplir.
  - Tableaux : clic droit sur une étiquette, une valeur, l'espace sous les lignes, la tête d'un
    groupe (Board), une carte, un jour (Calendar) : `CtxTarget::Table(table, TableAt)`, détails
    dans `library.table.ctx`, menus dans `screens/table_ctx.rs`. Couleurs d'étiquette : les neuf
    de Notion (`LABEL_COLORS`) ou `#rrggbb` (roue, `WheelFor::TableLabel`) ; une étiquette créée
    prend la couleur la moins utilisée.
  - `View::wrap` (champs repliés à la ligne, 8 lignes au plus, lignes de hauteur variable),
    `View::off` (onglet masqué, rendu par le clic droit ou Filter › Views ▸), défilement des
    onglets à la molette. Filtre « Next 30 days » (`FilterOp::Next`) en tête ; les mois du filtre
    retirés à la demande de l'utilisateur (remplacés par Views).
  - Social media planning : Network en étiquettes multiples ; une vue par mois des publications
    (`FilterOp::Month`, `missing_month_views`), ajoutée seule (`follow_month_views` après une date
    posée ou une ligne datée). Import Notion (`import_notion::social_from`) : modèle reconnu par ses
    colonnes, vues par mois, membres par nom (`import_with`).
  - Verrouillage par onglets d'une organisation : `pin_shown` ne couvre plus le Vault quand la
    politique ne le coche pas. Une politique enregistrée sur un serveur 0.3.9 a perdu ses onglets
    (champs inconnus) : la réenregistrer.

- **D-233 (09/12/2026, retours de 14:32 et 15:07 sur la 0.4.1) — listes longues, import
  des contacts d'une organisation, Windows Hello absent, menus de la Library.** 3 000 contacts :
  chaque image recherchait les doublons (`dedupe::find_duplicates`, noms repliés à chaque paire :
  25 s par image en debug avec des noms de même initiale). Les noms sont repliés une fois
  (`NameKeys`) et les groupes gardés dans `Session::dups_seen` tant que les contacts (id, `updated`)
  et les paires écartées ne changent pas. La table et les cartes des Contacts passent par
  `uniform_list` (`Scrolls::contacts`, `Scrolls::cards`, cartes de hauteur fixe, autant par rangée
  que la largeur mesurée en tient : `ContactsUi::cards_w`) : 50 ms par image. Le Vault était déjà
  en `uniform_list` (130 ms par image avec 3 000 éléments en debug) : rien à changer. Import des
  contacts depuis la section d'une organisation : vers son « Uncategorized », sinon son premier
  dossier où le membre écrit, sinon un « Uncategorized » créé par un admin (comme un nouveau
  contact) ; il partait dans My contacts. Organisation en Windows Hello sur un PC sans Hello :
  le mot de passe de la session Windows, demandé par la boîte de Windows
  (`CredUIPromptForWindowsCredentialsW`, compte courant) et vérifié par `LogonUserW` (compte
  Microsoft : nom en UPN ; trois essais), comme macOS demande le mot de passe du Mac sans
  Touch ID (`cleis_autofill::unlock::account_password_check`, bouton « Open with the Windows
  password »). Library : les onglets des vues défilent de côté à la molette (l'enveloppe des
  onglets, un bloc, prenait la largeur de la bande : rien ne dépassait) ; le sous-menu Views se
  ferme avec Filter ; les publications d'un Social media planning ne sont plus proposées comme
  projets (formulaire Event / Task). En suspens : essai réel du mot de passe Windows (compte
  local et compte Microsoft) sur un PC sans Windows Hello.
- **D-234 (09/12/2026, maquettes 69a à 69e validées à 15:3x) — à faire.** 69a : vues des mois
  et années passés décochées par défaut, rangées sous « Past » (repliée) dans Filter › Views.
  69b : bouton Page au coin haut droit de la case au survol, titre jusqu'au bout de la case.
  69c / 69c2 : Shared sync sous Sync ; « New shared sync » ouvre le menu des places ; onglets et
  dossiers partagés choisis, et modifiables ensuite (« ··· › What is shared »). 69d : contacts
  d'une organisation tenus dans une boîte mail (Outlook, Google), connexion scellée dans
  l'organisation (tout ordinateur d'admin synchronise), choix « Read only » ou « Read and
  write ». 69e : par compte, « Read only » ou « Read and write » (My calendar écrit dans le
  calendrier choisi), puis un interrupteur pour partager ou non les tâches. Team Planning : la
  ligne de la barre latérale du calendrier masquée quand la vue Team (personnes, groupes) est
  choisie.

- **D-235 (09/12/2026, demandes de 16:02 à 16:35) — calendrier et membres.** Les boutons de
  pouce de la souris (et Alt+← / →) parcourent aussi l'état du calendrier (`nav::Cal` : vue,
  étendue, jour, carte ou tâche ouverte, calendrier seul, panneau, menus New / Share / cloche,
  formulaire : fermé par Retour, il attend dans `AgendaUi::nav_form`). Un calendrier, une
  personne ou Team Planning cliqué s'affiche seul même décoché (`outside::shows`,
  `shown_people`, `shows_event`). Maquette 69e codée : par compte « Read only » / « Read and
  write » (`OutsideCal::mine`, copie `Event::copy`, jamais relue), interrupteur Tasks à la
  place des cases par calendrier. Plus de rôle à côté d'une personne dans le sélecteur du
  calendrier. Un administrateur renomme un membre (`MemberChange::name`, clic droit › Rename… ;
  même hiérarchie que la photo) ; le membre garde la main par Edit profile (`/v1/me`).
  Restent à coder : 69c / 69c2 (Shared sync, dossier gardé chez soi et copie partagée, places
  par l'API), 69d (contacts d'organisation dans une boîte mail, Read only / Read and write),
  puis l'audit complet demandé à 16:16.

- **D-236 (09/12/2026, maquettes 69c / 69c2, réponses de 16:57 et 16:59) — Shared sync.** La
  carte passe sous Sync. « New shared sync » et « Join » ouvrent un menu de places : Google
  Drive, OneDrive, SFTP, Folder. Google Drive et OneDrive : par le web, avec **un compte commun
  auquel tout le monde se connecte** (choix de l'utilisateur) — `drive.file` / le dossier
  d'appli ne donnent à Cleis que ses propres fichiers, les mêmes pour toute connexion à ce
  compte ; « chacun son compte » demanderait l'accès restreint `drive` chez Google et
  `Files.ReadWrite.All` chez Microsoft (`sharedWithMe` retiré en novembre 2026) : écarté. Un
  shared sync reste une organisation en dossier partagé (D-78) ; son magasin à une place est
  `folder_store::RemoteStore` (fichiers à plat : `ops/a/1.json` → `ops~a~1.json`, sous
  `Cleis-share/<nom>` ; liste par `remote::names` ; connexion renouvelée gardée par
  `keep_renewed_sign_in`), sa connexion dans `SftpSecret::place`. Ce qui est partagé
  (`shared_sync::Shared`, réglage `shared_sync:<clé>`) : des dossiers du Vault et des Contacts ;
  le dossier **reste dans le coffre**, sa copie est un espace du shared sync donné à tous
  (`org_new_shared_space`), et `shared_follow` (avant chaque synchro) porte les changements
  dans les deux sens : même élément = id tourné par l'id du shared sync (`pair`, sans table),
  le dernier changement gagne, un élément déjà porté et inchangé qui manque d'un côté a été
  supprimé (`seen`). « ··· › What is shared » rouvre les cases ; un dossier décoché n'est plus
  suivi (sa copie reste aux autres). Essais : `shared_sync_mirrors_a_folder` (org.rs),
  `shared_sync_in_an_account` (cloud.rs, faux Graph et Drive : `:/children`, `pageSize`).
  **Restent** : Library et Calendar dans ce qui est partagé ; NAS (WebDAV) et GitHub dans le
  menu (liste des fichiers à écrire et à essayer) ; plusieurs shared syncs dans un même compte
  au moment de « Join » (le premier est pris) ; un membre arrivé après la création reçoit les
  dossiers par Members, comme pour une organisation ; 69d.

- **D-237 (09/12/2026, maquette 69d, « Read only » / « Read and write », « Tout admin ») —
  contacts d'une organisation dans une boîte mail.** Settings › <organisation> › Contacts
  (`screens/org_contacts.rs`, admins). Une boîte par organisation (`cleis_core::mailbox::Mailbox`,
  enregistrement `mbox`) gardée dans l'**espace des admins** (`SpaceInfo::admin`, mode Standard :
  tout admin l'ouvre par la clé de l'organisation ; jamais listé : `take_calendars`,
  `OrgSession::hidden`). Connexion par le navigateur : Microsoft `Contacts.ReadWrite`, Google
  `…/auth/contacts` (accès sensible, à déclarer sur l'écran de consentement). Un dossier Cleis
  est lié à un dossier de contacts Outlook (créé s'il manque ; Uncategorized → le dossier
  Contacts par défaut) ou à un groupe Google (`myContacts` par défaut). `mailbox::plan` compare
  les deux côtés avec le dernier état lié (`Linked` : id, `changeKey` / `etag`, date Cleis) :
  nouveau, changé, supprimé de chaque côté ; changé des deux côtés : le dernier gagne (le
  contact Cleis garde son historique d'annulation, pas une version à part). Read only : rien ne
  part, un contact supprimé dans Cleis revient. Mêmes champs dans les deux sens (noms, société,
  e-mails, téléphones, adresses, anniversaire, notes) ; champs personnalisés, étiquettes, photo,
  type restent dans Cleis. Synchro toutes les 3 min par le minuteur (`mailbox_due`, jamais en
  démo ni en essai), « Sync now », ligne « synced … by <ordinateur> ». Essais :
  `mailbox::tests` (conversions, plan), `organization_contacts_in_a_mailbox` (cloud.rs, faux
  Graph `/me/contactFolders`, `/me/contacts`). **Restent** : essai réel Outlook et Google ;
  deux admins qui synchronisent au même instant (le dernier enregistrement de la boîte gagne) ;
  plus de trois e-mails côté Outlook (les suivants restent dans Cleis).

- **D-238 (09/12/2026, 18:25 « Fini les écarts avant l'audit ») — écarts de 69c / 69c2 / 69d
  comblés.** Shared sync : la Library et le Calendar se partagent aussi (maquette 69c2). Une
  page du haut de la Library privée est partagée avec toutes les pages sous elle ; ses copies
  vivent dans l'espace calendrier du shared sync (où est sa Library), ids appariés (`pair`),
  même document Loro des deux côtés (`merge`), seul le parent est tourné d'un côté à l'autre ;
  un changement se voit par `PageDoc::stamp` (version du document, pas la date à la seconde) ;
  le contenu d'un fichier suit sa description (`files`, morceaux rescellés du côté qui les a).
  Calendar › My calendar : le partage de mon calendrier avec ce shared sync passe à « titres
  compris » (`calendar_share`, dans `publish_mirrors`), décoché : rien — le mécanisme existant
  des calendriers publiés, pas de copie des événements (sinon chaque carte apparaîtrait deux
  fois chez moi). Menu des places : NAS (WebDAV, dossiers créés par MKCOL quand le serveur
  répond 409) et GitHub en plus, par la boîte des places (`PlaceDialog::shared`, dossier
  `Cleis-share`) ; Join liste les shared syncs d'une place quand il y en a plusieurs
  (`choose_dialog`). 69d : modifié des deux côtés, le dernier changement gagne et l'autre version
  est gardée dans l'historique du contact (`Contact::versions`, `SetAside`, 5 au plus), onglet
  History : « Use this version » (Ctrl+Z). Rôles : plus à côté du nom dans Server (« Signed in
  as ») ni dans le profil de l'organisation (l'e-mail à la place) ; la colonne Role de Members
  reste (c'est là qu'on les change). **Restent** : GitHub comme place d'un shared sync n'a pas
  d'essai de bout en bout (le faux GitHub ne sert que le fichier du coffre) ; les liens d'une
  page partagée vers d'autres pages pointent vers les originaux.

- **D-239 (10/12/2026, 02:32, maquettes 71a à 71f validées) — suites de l'audit du 09/12.**
  Tout le rapport `docs/AUDIT-2026-12-09.md` (lots A à E, texte 35) passe dans la 0.4.2, qui
  n'est construite qu'une fois tout fait et vérifié. 71a : une case (`ui::tick_box`, 16 px) ;
  entrées allumé / éteint des menus de la barre latérale en cases, menu laissé ouvert. 71b : la
  barre de sélection du calendrier (en bas au centre) dans tous les onglets. 71c : étiquettes
  des Contacts renommées, colorées, supprimées. 71d : onglet Linked du Vault, montré **seulement
  quand l'élément est lié** ailleurs (de même pour les Contacts, qui le montraient toujours) ; on
  lie depuis le menu « … » / clic droit. 71e : import d'un .ics. 71f : recherche Ctrl+K dans
  tout Cleis, avec deux réglages (la fonction ; l'icône de la barre du haut). Deux défauts vus
  par l'utilisateur : une ligne passe sous l'onglet choisi (absente de la charte) ; la poignée
  qui redimensionne un panneau passe sous les lignes grises des dossiers.
  Fait (10/12) : poignée dans `deferred` ; onglet choisi qui couvre le contour de la scène.
  Barre de sélection = `ui::pick_pill` (Vault, Contacts, Library, Calendar) ; case =
  `ui::tick_box`. Étiquettes : couleurs dans `Preferences::contact_label_colors`, renommage et
  suppression en un Ctrl+Z (`screens/contact_labels.rs`). Linked : `inspector::links_of`.
  Import .ics : `screens/ics_import.rs` (bouton « + » des calendriers, ou fichier déposé ;
  occurrences d'une répétition lues d'un an avant à deux ans après ; « déjà là » = même titre,
  jour et heure, faute d'UID gardé par les événements de Cleis ; lieu ajouté aux notes ; un
  Ctrl+Z). Recherche partout : `screens/search_all.rs` (Ctrl+K réglable dans Shortcuts ;
  réglages `search_all` et `search_icon` dans General › Appearance, allumés par défaut ;
  résultats : éléments, pages et leur texte, contacts, événements et tâches, pages des
  réglages ; parties verrouillées exclues par `Session::hides`). Ctrl+Z de la Library : les
  pas d'une même action sur plusieurs pages portent une étiquette commune (`lib_batch`,
  `undo_order: Vec<(PageId, u64)>`) ; une copie (Duplicate, lignes cochées) naît à la
  corbeille puis en sort par un pas. Désabonnement d'un calendrier : `UndoStep::outside`.
  Reste en suspens : le réglage Ctrl+K pourrait rechercher aussi les titres des sections des
  réglages (seules les pages sont trouvées).

- **D-240 (10/12/2026, demandes de 11:15 à 13:11, maquettes 72a / 72b validées à 11:38) —
  tâches des projets, dossiers médias, tableaux, partage des contacts.**
  Liste Project du formulaire : lignes des tableaux de projets seulement
  (`library::is_projects`), numéro au bord droit, cherché ; dernière couleur
  (`CalendarPrefs::last_colour`) ; End date : le jour suivant choisi est la fin ; Notes absent
  d'une nouvelle page projet. 72a : sous-tâches dans le formulaire (`WorkForm::subtasks`,
  `sub_box`). 72b : bloc Tasks comme My Tasks (`screens/lib_tasks.rs`, `TasksUi`), filtres
  état / personne / date, sous-tâches dépliées ; une page qui contient ou montre un tableau de
  projets liste les tâches de tous ses projets (`task_pages`). Bloc code : bouton copier,
  toujours visible (au survol, il ne recevait pas le clic dans les essais). Titres dépliables
  H1 à H3 : un bloc Toggle dont `view` vaut `h1`…`h3` (`Block::heading`,
  `set_toggle_heading`) — pas de sorte de bloc nouvelle, tout le comportement des toggles
  reste. Dossiers médias : sous-dossiers dans l'arbre (`library::in_media`), flèche seulement
  s'il y a des dossiers, tuile de dossier à onglet, nom centré, un clic pour entrer ; tuiles en
  16:9. Tableaux : une largeur réglée à la main fige toutes les colonnes affichées
  (`start_resize` reçoit les largeurs montrées) et un tableau dont toutes les colonnes ont leur
  largeur ne s'étire plus ; une colonne glissée par son en-tête prend la place de l'autre.
  Sortir un élément de sa page le délie (`unshow_page`, un Ctrl+Z avec le déplacement). Bloc
  lâché vite : posé où la ligne était (`drop_blocks_at_line`, page entière). Barre de
  sélection au bas de la fenêtre (`ui::WINDOW`, `deferred`). Grid → Planning ; vue Team : une
  tâche sur plusieurs jours en un bloc. Contacts d'une organisation (demande de 12:18) : tous
  les dossiers de contacts sont à tous comme le calendrier (`screens::org::everyones`), hors
  des listes d'espaces, clés données à la création et rattrapées par l'appli d'un admin
  (`give_everyones`). Adhésion après déplacement d'une organisation : `lookup` et `join`
  suivent la réponse « moved ».
  En suspens : maquettes 73 (partage par calendrier de compte, couleur et image de fond).
- **D-241 (10/12/2026, demandes de 13:05 à 13:59, maquettes 73a à 73c validées à 13:56) —
  partage par calendrier de compte, réglages suivis d'un ordinateur à l'autre, fond.**
  73a : chaque calendrier d'un compte Outlook / Google a son partage (`OutsideCal::share`,
  `None` = celui de My calendar) ; menu « {nom} on other screens » sur la ligne de la barre
  latérale et dans Settings › Calendar ; `publish_mirrors` range les événements par partage.
  Réglages : les groupes `calendar`, `library`, `autofill`, `tabs`, `profile` de
  `Preferences` se fusionnent réglage par réglage (`settings::GROUPS`, date du groupe à défaut)
  — le groupe entier écrasait les choix d'un autre ordinateur. Comptes : jetons, organisations
  et shared syncs voyagent déjà par le coffre ; un compte dont le jeton est arrivé sans ses
  calendriers est repris au démarrage (`outlook::restore_accounts`). Les places de
  synchronisation (`SyncConfig`) restent propres à chaque ordinateur (secrets de l'appareil).
  73b / 73c : `Preferences::background` (teinte ; gris si `None`), `background_image` (date du
  choix ; image JPEG ≤ 2560 px dans le réglage de coffre `background_image`, donc sur tous les
  ordinateurs), `background_opacity` (18 par défaut). La teinte garde la clarté de chaque jeton
  (`theme::tinted`, saturation ≤ 0,28) : les écarts entre fenêtre, panneaux, cartes et menus
  restent. L'image est dessinée à √o sous la fenêtre et `bg` / `surface` la laissent passer à
  √o : un panneau la montre à o, comme le dit le curseur (deux couches à o donneraient o²).
  Curseur d'opacité sur la ligne de l'image (demande de 13:59) ; explications en info-bulles.
  73g à 73j (validées à 14:59) : l'image se montre par parties — Frame (barre de titre, onglets,
  bords : `chrome`), Side panels (barres latérales, inspecteurs : `surface`), Center (`bg`) —,
  cochées à gauche du dessin de la fenêtre (cliquable). Content backing (85 %) : chaque partie
  garde sa couleur sur l'image à cette opacité, sur toute sa hauteur. Pour qu'aucune couche ne
  s'empile, l'image est redessinée sous chaque partie (`ui::backdrop`, alignée sur la fenêtre par
  la place relevée à l'image précédente) : racine (cadre), scène (centre), onglet actif, et
  chaque panneau latéral par `ui::side_bg` à la place de `.bg(t.surface)`. Les champs suivent
  (`col.background` à l'opacité du fond). Opacité de l'image par défaut : 100 %. La vignette est
  le bouton (comme la photo de profil).
  En suspens : maquette 73d (compte de travail par Microsoft / Google, boîte partagée vers Team
  Planning et contacts du serveur).

- **D-242 (10/12/2026, demandes de 15:15 et 15:33) — types, étiquettes partagées, champs des
  contacts, import sans champ créé.**
  Types de contact : ni créés ni listés dans la barre latérale gauche ; le « + » d'une section y
  crée directement un dossier. Un type se crée, se choisit et se supprime dans le panneau du
  contact (menu Type : New type…, Delete the type X) ; filtre par type dans Filter
  (`ContactPicks::types`). Étiquettes : la couleur d'une étiquette posée sur des contacts d'une
  organisation va dans un enregistrement de l'organisation (`clabel`, `SharedLabels`, un par
  organisation, dans `contact_types::types_space`) : tous les membres la voient pareil ; une
  couleur effacée reste datée (vide) pour qu'une fusion ne la ramène pas. Les couleurs propres
  à une personne se fusionnent étiquette par étiquette entre ses ordinateurs
  (`contact_label_colors` dans `settings::GROUPS`). Le serveur doit connaître la sorte
  `clabel` (`RECORD_KINDS`) : serveur à mettre à jour avec l'appli. Champs : corbeille au survol
  d'un champ personnalisé dans la fiche (valeurs effacées sur tous les contacts, retiré des
  types ; confirmation s'il y a des valeurs). Import CSV : une colonne sans champ Cleis devient
  une ligne « Nom : valeur » des notes (`Target::NoteLine`, Google : `NoteByLabel`) ; un champ
  n'est créé que s'il est choisi dans l'étape des colonnes ; une colonne du nom d'un champ
  existant le remplit.
  Outlook (réponse de 15:33) : option B retenue — étiquettes Cleis ↔ catégories Outlook ; les
  champs restent copiés tels quels (Société = PRESTATAIRE si Outlook le dit).
  Fait : `categories` lues et envoyées par Graph (`Remote::labels`, comparées par `plan`) ;
  Google garde les étiquettes dans Cleis. Pas fait (non demandé) : rapprochement au premier lien,
  « ne jamais supprimer dans Outlook ».
  Vue Calendar d'un tableau (demande de 15:50) : les tâches dont le projet est une ligne montrée
  par la vue, sur leurs jours (`lib-mtask-<tâche>-<jour>`), jamais celles d'un autre tableau ;
  sans colonne date, la vue montre quand même les tâches.
- **D-243 (10/12/2026, demande de 16:17) — import Notion : images et fichiers joints.**
  Une image ou un lien vers un fichier local seul sur sa ligne de l'export Markdown devient un
  fichier de la page dans la Library (bloc File visant ce fichier, aperçu pour une image,
  vue fichier sinon) ; son texte de remplacement, même sur plusieurs lignes, ne casse plus la
  page. Un fichier absent de l'archive reste en texte. Les encadrés Notion (`<aside>`) : la
  ligne d'emoji devient l'icône, le texte et les citations entrent dans l'encadré, le reste
  suit en blocs. `####` et plus profond deviennent H3 ; une citation sur plusieurs lignes reste
  un seul bloc ; un lien sans texte `[](url)` est retiré. Cœur : `Imported::attachments`
  (`Attachment` : page, bloc, chemin, nom) ; l'appli les range par `store_file` +
  `PageDoc::new_file` puis vise le bloc. Pas de fichier joint quand on colle du Markdown.
  Export de l'utilisateur réadapté à la main (onglets Notion → sous-pages) : pas d'outil.
  Tables (demande de 16:36, export « Outils ») : une colonne dont la moitié au moins des
  valeurs sont des contacts de Cleis devient une colonne Contact (`contact_in` : adresse
  e-mail, ou nom porté par un seul contact, sans accents ni « (…) ») ; une valeur qui n'est
  pas un contact reste écrite (D-154). Une colonne dont toutes les valeurs sont des membres
  devient People. Une liste courte séparée par des virgules dont les éléments reviennent
  devient des étiquettes (Multi). Une sous-liste reste sous son élément (elle était aplatie).
  Aucun contact n'est créé par l'import.
  Tableau de projets (demande de 18:01, export « Projets Stratégie ») : une table Notion avec un
  statut et un client ou un numéro de dossier devient le tableau de projets de Cleis
  (`projects_from`, `project_role`, `project_option`) : Dossier → No., Client → Client (contact
  lié ou nom tel quel), Statut → Status (À faire, En cours, Stand-by, Terminé), Facturation →
  Billing, Personne assignée → People (membres ; les autres dans une colonne « (names) »),
  Typologie → Type (Projet, Appel d'offre → Tender), Échéance → Due ; Commentaires en texte ; une
  colonne vide n'est pas reprise.
- **D-244 (10/12/2026, maquettes 73d-73f validées) — compte professionnel, boîte partagée.**
  Settings › Server : carte « Sign-in methods » (Microsoft, Google : Set up / Edit ; SMS :
  interrupteur, la passerelle reste dans `cleis-server.toml`). La fenêtre d'un fournisseur
  commence par « Sign in with a work account » : connexion par l'inscription de Cleis
  (`MICROSOFT_CLIENT_ID`, Google intégré), le tenant (`tid`) ou le domaine (`hd`) lus dans le
  jeton d'identité (`Grant::tenant`) remplissent Advanced (tenant, client id, domaine) ; une
  inscription maison reste sous Advanced. Microsoft connecté : boîte partagée (`equipe@…`, vide =
  celle du compte), ses calendriers lus (Entrée ou sortie de la case), « Calendars → Team
  Planning » (cochés un à un) et « Contacts → Organization contacts », chacun Read only / Read
  and write. Save écrit le fournisseur sur le serveur et garde la boîte (`Mailbox` : `shared`,
  `tenant`, `calendars`, `calendars_on`, `calendars_write`, `contacts_on`) dans l'espace des
  admins ; contacts allumés sans dossier lié : chaque dossier de contacts de l'organisation est
  lié (`mailbox_link_all`). Accès demandé : `Contacts.ReadWrite(.Shared)`,
  `Calendars.ReadWrite(.Shared)` (`MS_WORK_SCOPES`), chemins Graph `/users/<boîte>` (`base()`).
  Calendriers (73f) : lus par le Cleis d'un admin sur une semaine en arrière et quatre mois,
  rangés comme événements du calendrier de l'organisation (`OutsideRef::lane`, `lane_colour`,
  `lane_write`, clé `mbox:<boîte>:<calendrier>`), donc vus de tous les membres, seulement dans
  la vue Team (une ligne par calendrier, au-dessus des personnes, sur plusieurs jours en bloc) ;
  un événement privé est « Busy » hachuré, titre et notes jamais gardés. Read and write : un
  événement changé dans Cleis repart (PATCH) à la synchro suivante ; Read only : les cartes ne
  s'ouvrent pas. Décoché ou interrupteur éteint : ses événements sont retirés (la boîte n'est pas
  touchée). Settings › <organisation> › Calendar (73e) : carte Mailbox (Sync now, Disconnect,
  interrupteur, accès, calendriers et leur nombre) ; Settings › Contacts : interrupteur
  « Contacts → Organization contacts ».
  Pas fait : boîte partagée Google (Google n'en a pas ; sa fenêtre s'arrête à la connexion),
  création ou suppression d'un événement de la boîte depuis Cleis, glisser une carte de la boîte
  dans la vue Team (le clic ouvre le formulaire).

- **D-245 (10/12/2026, maquettes 70a-70j validées, 70f : sans étiquettes d'activité sous les
  cartes) — onglet Billing.** Onglet entre Contacts et Health, éteint par défaut
  (`Tabs::billing`, Settings › Navigation), montré aux seuls membres de l'espace Billing de
  l'organisation affichée (`SpaceInfo::billing`, de bout en bout, jamais dans le Vault ni proposé
  d'office à une invitation : ses membres s'ajoutent dans Settings › Spaces). Un admin sans espace
  le crée (« Create the Billing space ») ; un repère `bspace` dans le calendrier de
  l'organisation dit aux autres qu'il existe (pas de doublon). Modèle `cleis_core::billing`
  (sans E/S) : catalogue d'activités (jour, heure, forfait, section), coût de chacun (salarié,
  freelance) gardé dans l'espace des admins, Who sees what (coûts jour, temps par personne,
  marges ; temps prévu ou fait), réglages de la société, devis, factures et avoirs (historique
  d'états, paiements, client figé à l'émission), achats, `ProjectBill` (qui porte le dépassement,
  responsable), `Shared` (coût interne de chaque projet calculé par le Cleis d'un admin pour les
  autres, coûts publiés seulement si « Everyone »). Sortes `bset`, `brates`, `bcosts`, `bquote`,
  `binvoice`, `bpurchase`, `bproj`, `bshared`, `bspace` (serveur à mettre à jour).
  Un projet est une ligne d'une table de projets de la Library ; son temps vient des tâches et
  événements du Calendrier qui portent son projet (`Task/Event::activity`, `uncounted`) : jours
  vendus (lignes d'activité du devis signé, sinon du dernier non refusé), passés, dépassements
  valorisés au tarif de vente, marge brute (devis − achats), nette (− temps interne au coût de
  chacun ; un freelance passe par ses achats). Écrans : Overview (70j), Projects et vues
  In production / To invoice / Overdue (70a, filtre, colonnes, groupement, période), cockpit
  (70b : par activité, dépassement, Carried by, Quote the overrun, facturation), devis (70c :
  lignes du catalogue, section créée au besoin, prévisionnel jamais imprimé, mentions, Preview,
  PDF, Send, Mark signed, Convert to invoice → acompte et solde en brouillon), factures (70d :
  brouillon éditable, Issue numérote dans l'ordre et fige, contrôles des mentions, historique,
  paiements, avoir, Factur-X), achats (70e : dépôt ou choix de fichiers, Factur-X lu, projet /
  activité / catégorie, refacturation, Approve / Dispute / Paid), clients et freelances, Rates &
  costs (70i), Settings › Billing (70h, admins), onglet Billing d'un contact (70g), Calendrier
  (70f : activité et « Counts toward the project » dans le détail, barre vendu / passé et bouton
  vers Billing pour les membres seulement, section Projects, vue Time).
  Choix de l'utilisateur : tout fait maison pour l'instant, pas de plateforme agréée ; l'envoi
  part par e-mail (Graph `sendMail`, jeton renouvelé pour `Mail.Send`/`.Shared`) depuis le compte
  connecté dans Settings › Server, PDF joint. Factur-X : XML CII EN 16931 (`cii_xml`), PDF/A-3b
  (Geist embarquée, intention de sortie sRGB CC0, XMP Factur-X, pièce `factur-x.xml` en
  `/AFRelationship /Data`, convention française vérifiée). Numérotation sans trou : un de plus que
  le plus haut de l'année (`next_number`). Une facture émise ne se supprime ni ne se modifie ;
  une facture rejetée ne compte plus dans le facturé. Ctrl+Z propre à l'onglet (`Billing::undo`),
  détails d'un contact compris.
  Corrigé en passant (synchro) : un espace créé ici et pas encore connu d'une réponse du serveur
  n'est plus retiré avec ses enregistrements (`OrgSession::making`, gardé jusqu'à un état qui le
  liste) ; ses enregistrements attendent la synchro suivante au lieu d'être refusés ; plus deux
  synchros à la fois depuis Billing ; l'espace des admins n'est plus proposé à une invitation.
  Pas fait : plateforme agréée (PA, réception, statuts automatiques), envoi par un compte
  Google, validation PDF/A par un outil officiel (veraPDF) à faire sur une facture réelle.

- **D-246 (10/12/2026, demande de l'utilisateur) — interrupteurs d'un tableau.** Le panneau
  Columns d'un tableau avancé se termine par une section « Table » : « Rows are projects »
  (`Meta::projects`, clé `projects` de la page) et « Dates in the Calendar » (`Meta::calendar`,
  id de la colonne de date montrée ; plusieurs colonnes de date : choix de l'une). Éteints par
  défaut pour tous les tableaux, anciens compris ; allumés à la création par les modèles Projects
  (`projects`) et Social media planning (`calendar = date`), donc aussi par l'import Notion d'une
  base de projets. Remplacent la détection par les champs (`is_projects`, gardé pour l'import) :
  liste Project du formulaire, bloc Tasks, Billing ne lisent que `projects` ; `dated_tables` ne
  liste que les tableaux allumés (calques Depuis Cleis), l'allumage coche le calque chez celui qui
  le fait. Les deux passent par `lib_change` (Ctrl+Z, synchronisés avec la page).
  Pourquoi : les tableaux importés de Notion n'étaient pas reconnus ; l'utilisateur choisit.

- **D-247 (11/12/2026, demande de l'utilisateur) — langue des documents, cadre de facturation.**
  Settings › Billing › Documents › Language (`Settings::doc_language`, `fr` par défaut) : devis,
  factures, avoirs et leurs e-mails s'écrivent dans cette langue quelle que soit celle de
  l'interface (une facture se rédige en français ; en langue étrangère l'administration peut
  exiger une traduction). `i18n::scoped(tag)` : langue du fil courant le temps d'un document
  (jamais la langue globale : les essais tournent en parallèle). Dates des documents avec
  l'année (`full_day`), mentions par catégorie d'opération (« livraison de biens », « prestation
  de services »), option pour la TVA sur les débits dans les termes de la loi, conditions laissées
  par défaut traduites (`doc_default`). Facture d'acompte titrée comme telle.
  Factur-X : BT-23 « cadre de facturation » (`business_process` : B/S/M selon l'opération,
  4 pour le solde après acompte, sinon 1) avant le profil EN 16931 ; BT-3 selon le document
  (`type_code` : 380, 386 acompte, 381 avoir, 503 avoir sur acompte).
  En suspens : B2/S2/M2 (facture déjà payée) non émis ; cadre choisi à la main non proposé.

- **D-248 (11/12/2026, demande de l'utilisateur) — calendrier : seules les cartes touchées
  s'animent.** Cocher ou décocher un calendrier, une personne, un groupe, un filtre ou « seul » ne
  refait plus apparaître toute la grille (remplace le fondu du 07/12) : la grille entière ne
  s'anime qu'au changement de période, de vue ou des week-ends (`view_period`, `Flip::cold`).
  Une carte qui arrive apparaît en fondu (`Flip::opacity`, 180 ms), une carte retirée reste
  dessinée le temps de s'effacer (`AgendaUi::fade`, instantané des cartes avant le changement
  pris par `calendar_prefs_with` et `calendar_solo`, `drawn` pour la semaine et le mois ; `shown`
  ne les compte plus), les autres glissent à leur place. Mouvements réduits du système : rien ne
  s'anime.

- **D-249 (11/12/2026, maquettes 74a–74l validées à 11:56) — réglages raccourcis, une page
  Accounts, Sync & backups en tableau.** Navigation (74i) : My account = Security (ex-Account,
  avec Devices), Accounts, Sync & backups, General (avec Navigation et Keyboard shortcuts),
  Autofill, Calendar, Library, Import & export ; organisation = Organization (profil du membre,
  serveur, sauvegardes), People (membres, espaces), Security (politique, chiffrement), Calendar,
  Mailbox (ex-Contacts), Billing, Import & export. Les ids internes restent (`Account`,
  `Preferences`, `Server`, `Members`, `Security policy`) : `settings::canonical` ramène les
  anciens (`Devices`, `Navigation`, `Spaces`…) à leur page, `on_page` les compare ; pages réunies
  par `merged`, le premier titre prend le nom montré, les suivants sont des titres de partie
  (`ui::page_heading`, `begin_page`). Une seule page Accounts : un compte extérieur (Microsoft,
  Google, GitHub, NAS) servi pour ce qui est coché ; Cleis ne demande pas pro ou perso (réponse
  de l'utilisateur). Les calendriers d'un compte dont le propriétaire n'est pas le compte (Graph
  `owner`, Google rôle autre que *owner*) ne sont ni partagés aux membres ni comptés comme ceux de
  la personne (remarque du 11/12 12:19).

- **D-250 (11/12/2026, réponse de 15:07) — tous les droits d'un coup.** Une connexion Microsoft
  demande les fichiers du coffre (`Files.ReadWrite.AppFolder`, `Files.ReadWrite` pour un dossier
  choisi), les calendriers (`Calendars.ReadWrite`, `.Shared`), les contacts
  (`Contacts.ReadWrite`, `.Shared`) et l'envoi (`Mail.Send`, `.Shared`) ; Google : `drive.appdata`,
  la liste des calendriers, leurs événements, les contacts (le sélecteur de dossier de Google garde
  `drive.file` seul). Chaque usage s'allume ou s'éteint ensuite dans Settings › Accounts sans
  reconnexion ; le coffre va dans un compte déjà connecté par « Use » (jeton de renouvellement
  du compte). Renouvellements inchangés (droits de chaque usage) : les comptes connectés avant
  continuent ; un compte d'avant la 0.4.5 se reconnecte une fois pour le reste. Risque accepté
  par l'utilisateur : un tenant qui réserve l'un de ces droits à l'administrateur refuse la
  connexion entière.

- **D-251 (13/12/2026, demande de 01:09) — Reelin dans la même organisation ; Billing sort de
  Cleis.** Reelin (son propre dépôt, note « Reelin sur le serveur de Cleis » du 11/12)
  garde ses données dans l'organisation de Cleis. Ce que Cleis en porte dès la 0.4.6 :
  - Sortes `r.` puis 1 à 32 minuscules ou `_` (`cleis_core::is_record_kind`), acceptées par
    le serveur (`push`) et par le coffre (`org.rs`, copie reçue), scellées comme les autres ;
    `Vault::put_reelin`, `reelin`, `purge_reelin` (reprise du correctif `outils/cleis-r.patch`
    de Reelin).
  - Espace d'une autre appli : `SpaceInfo::app` (`Some("reelin")`), caché partout comme
    l'espace des admins (`OrgSession::hidden`, `take_calendars`). Reelin crée ses espaces
    réservés (D-207) avec ce champ.
  - Formats partagés gelés : `contact`, `ctype`, `clabel`, `bset`, `brates`, `bcosts`,
    `bquote`, `binvoice`, `bpurchase`, `bproj`, `bshared` ; fixtures dans
    `crates/cleis-core/tests/formats/` (tirées de la démo par `write_format_fixtures`), essai
    `formats.rs` ; tout changement s'annonce dans `docs/FORMATS.md`.
  - Compteur du serveur : `POST /v1/counter` (`NextNumber { name, floor }` → `NumberReply`),
    une instruction SQLite (`INSERT … ON CONFLICT … RETURNING`), jamais deux fois le même
    numéro, jamais sous `floor` (reprise après Billjobs, D-22 de Reelin) ; rôle qui ajoute des
    éléments. Limite : une organisation en dossier partagé rejoue l'opération sur chaque copie
    (deux postes hors ligne peuvent tirer le même numéro) ; Reelin vise le serveur du NAS.
  - Robot sans fenêtre (point 5 de la note) : rien à coder dans Cleis, c'est un membre de
    l'organisation (ordinateur ajouté, D-193) avec la clé des espaces de Reelin ; à faire côté
    Reelin. Accès au code (point 6) : dépôt public.
  - Billing (lot 70, D-245) sort de l'interface : plus d'onglet, de page Settings › Billing, de
    réglage Billing tab ni d'onglet Billing d'un contact ; Reelin reprend écrans et logique
    (D-32 de Reelin). Restent : les sortes `b…` au serveur, les types de
    `cleis-core/src/billing.rs` (`ContactBilling` sur les contacts), l'API du coffre, le temps
    passé du Calendar (vue Time, lignes d'un projet, lu par Reelin) et la colonne Billing des
    tables de projets. Le code des écrans (`screens/billing.rs`, `bill_docs.rs`, `bill_rates.rs`,
    `bill_pdf.rs`) reste compilé mais n'est plus atteint : à effacer quand le temps passé ne
    dépend plus de `bill_projects` (en suspens).
  - En suspens (non bloquant pour Reelin) : droits d'écriture par sorte `r.…` réglables,
    transfert de propriété d'un espace réservé, « Number » traduit « Nombre » dans les devis
    (sans objet depuis la sortie de Billing).

- **D-252 (14/12/2026, demande de 12:00) — Types de contact retirés ; champs choisis par
  personne.** Le code des types est supprimé (`contact_type.rs`, `screens/contact_types.rs`,
  barre Type, filtres, modèles, `ctype`). Réponse de l'utilisateur : « Option B, mais il
  restent des champs customs si des contacts les utilisent. On choisit les champs par
  personne, ce qui facilitera l'import et synchro des contacts de l'entreprise. »
  - Une fiche ne montre que les champs qu'elle remplit (et ceux ajoutés depuis son ouverture,
    vides jusqu'à la saisie) ; « Add a field » propose les champs des contacts qu'elle n'a pas
    (les plus employés d'abord) ou un nouveau champ (`screens/contact_fields.rs`).
  - Un champ voyage avec le contact : `Contact::field_defs` (id, nom, sorte), écrit à chaque
    enregistrement (`column::field_defs_of`) ; un autre membre, un import, une synchro ajoutent
    les champs inconnus à leurs colonnes (`adopt_field_defs`, cachés dans la liste). Avant, les
    champs d'une organisation n'arrivaient aux membres que par ses types.
  - Une fois par coffre (`retire_types`) : les champs des types (et les définitions des types
    d'une organisation) sont repris ; ceux qu'aucun contact ne remplit sont supprimés ; la
    liste et les copies locales `ctype` sont oubliées. Le serveur accepte toujours `ctype`
    (une appli plus ancienne n'est pas refusée). `docs/FORMATS.md` noté pour Reelin.
  - En suspens (maquette 79b) : « – » d'un champ = le retirer de cette personne seulement, la
    suppression pour tous passant par Columns (aujourd'hui la corbeille de l'inspecteur supprime
    pour tous).

- **D-253 (14/12/2026) — Import des mots de passe en XML et en HTML.** Lus dans la même table que
  le CSV (mêmes étapes) : KeePass 2 XML (groupes en dossiers, corbeille et historique laissés),
  SafeInCloud, Sticky Password, et toute liste d'éléments répétés (KeePass 1, Password Safe,
  Password Dragon) ; HTML : tableaux à en-tête (export HTML de KeePass, page enregistrée),
  tableaux de détails à deux colonnes, Clipperz. Formats lus d'après leurs exports et les
  importeurs de Bitwarden, sans en reprendre le code (`import_xml.rs`, `import_html.rs`,
  `roxmltree`).

- **D-254 (14/12/2026) — Fichier HTML vivant dans une page.** Choix de l'utilisateur parmi
  trois voies (image prise par la vue web, vue web vivante, les deux) : la vue web du système
  (WebView2, WKWebView) est posée sur la fenêtre d'aperçu d'une page quand elle est entière
  dans la page, scripts compris ; coupée par le défilement, sous un menu, un dialogue ou la
  visionneuse, elle est cachée et l'aperçu de Cleis reste dessous (`ensure_inline_web`,
  `Files::inline_webs`). Les bords de 10 px restent à Cleis (redimensionnement), le pied ouvre
  la visionneuse. À vérifier sous Windows et macOS (Linux n'a pas de vue web).

- **D-255 (14/12/2026) — Mise à jour du serveur : l'appli suit le redémarrage sans se
  reconnecter.** Le NAS était passé en 0.4.6 mais l'appli attendait : chaque lecture repassait
  par la connexion signée, que le nouveau serveur (sessions oubliées) refusait sans code de
  l'application d'authentification, et `/v1/hello` n'était jamais lu. Désormais `/v1/hello`
  (sans session) et l'état de la mise à jour (avec la session d'avant, « unauthorized » =
  nouveau processus) sont lus sans reconnexion, dix minutes d'horloge au plus. Le journal du
  serveur nomme le paquet pris (`qnap/CleisServer_0.4.6_x86_64.qpkg`, plus le motif cherché).

- **D-256 (14/12/2026) — Calendriers des collègues (Outlook « Calendriers des contacts »).**
  Ils manquaient dans Settings › Accounts : `/me/calendars` ne les rend pas toujours.
  L'appli lit aussi `/me/calendarGroups` puis les calendriers de chaque groupe, et suit les
  pages (`@odata.nextLink`). Limite documentée par Microsoft et ses forums : un calendrier
  ajouté seulement avec l'accès « disponibilité » de l'organisation peut rester absent de
  Graph ; à vérifier sur le compte de l'utilisateur.

- **D-257 (14/12/2026, demande de 12:00) — Le serveur quitte Cleis pour un dépôt commun.** Le
  serveur devient celui de toutes les apps (Cleis, Reelin…), dans un nouveau dépôt sous
  matv-studio, avec le socle commun (réponse : « Serveur + socle commun »). Nom à choisir par
  l'utilisateur (propositions dans `docs/ETAT.md`). Plan proposé, non commencé :
  1. Nouveau dépôt : `crates/` du serveur, du chiffrement (`cleis-crypto`), des formats
     partagés (types d'organisation, enregistrements, `RECORD_KINDS`, `FORMATS.md` et ses
     fixtures), du client réseau, et `local.rs` (API rejouée pour un dossier partagé) ;
     paquets serveur (QNAP, systemd, Docker), sa CI et ses versions à lui.
  2. Cleis et Reelin en dépendent par une étiquette du nouveau dépôt (dépendance git), mise à
     jour volontairement ; le serveur garde une version d'API (`/v1`) et ses migrations.
  3. La mise à jour du serveur depuis l'appli lit les versions du nouveau dépôt.
  - Fait le 14/12/2026 (choix de 17:05 : tout d'un coup, historique filtré, noms
    `seamline-*`) : dépôt `matv-studio/Seamline` (public), crates `seamline-crypto`,
    `seamline-proto` (`org`, `journal`, `ids`, `totp`, `RECORD_KINDS` ; réexportés par
    `cleis-core`, chemins `cleis_core::org::…` gardés), `seamline-net`, `seamline-server`, paquet
    QNAP, Docker ; décisions S-01 à S-04 dans Seamline. Cleis dépend de l'étiquette `v0.5.0`.
    Les builds de Cleis ne construisent plus de serveur : `tools/seamline.py fetch` prend dans
    l'archive de la version de Seamline les serveurs livrés (NAS, ordinateur ; noms
    `seamline-server-*`, `SeamlineServer_*.qpkg`, `seamline-server.exe`) ; plus d'archive serveur
    dans une version de Cleis. L'appli propose au serveur la version de Seamline avec laquelle
    elle est construite (`seamline_server::VERSION`) ; un serveur d'avant 0.5.0 (Cleis Server)
    cherche ses mises à jour chez Cleis : il passe à Seamline une fois à la main (« available »,
    info-bulle, sans bouton Update).
  - En suspens : formats de Cleis partagés avec Reelin (contacts, facturation) restés dans
    `cleis-core` ; Reelin passe à Seamline de son côté.

- **D-258 (14/12/2026, 14:24) — Calendriers ajoutés par un membre : jamais publiés comme les
  siens.** Dans l'équipe, les jours « <prénom> OFF »… paraissaient dans le
  calendrier de un membre : Graph donne pour propriétaire d'un calendrier celui qui l'a créé
  *ou ajouté*, donc un calendrier de collègue ou de groupe ajouté (Teams, Outlook) portait
  l'adresse de un membre, et Cleis le prenait pour le sien (D-249 ne regardait que `owner`).
  Seul le créateur d'un calendrier peut le partager : `canShare` faux, hors calendrier par
  défaut, en fait un calendrier d'autrui (propriétaire inconnu, `owner` vide), jamais publié aux
  membres. Effet chez les autres quand le Cleis de la personne qui l'avait ajouté est passé en
  0.4.7 et a relu ses calendriers (sa copie publiée est alors refaite sans eux).
  - En suspens : un calendrier créé par la personne et que la politique de l'organisation
    interdit de partager (`canShare` faux aussi) serait écarté ; à revoir si cela arrive.

- **D-259 (14/12/2026, maquette 79d validée à 14:24) — Health : ignorer un problème.** Bouton
  (œil barré, info-bulle « Ignore Weak », le problème de la ligne) à côté de Change, et menu ⋯ :
  « Ignore Weak », « Ignore all », « Open the item ». Une ligne ignorée quitte la liste et les
  compteurs et va dans la section « Ignored » sous la liste, repliée ; un clic la déplie
  (lignes pâles, « Stop ignoring »), l'état reste (`folded_sections`). Gardé dans les
  préférences du coffre (`Preferences::health_ignored`, fusionné par élément entre
  ordinateurs) avec la date du mot de passe : un mot de passe changé depuis refait le problème.
  Pour un mot de passe partagé, la ligne ignore le problème de tous ses éléments.

- **D-260 (14/12/2026, maquettes 79a et 79b validées à 14:24) — Contacts : métiers, champs.**
  - Métiers (« Trades ») : à part des étiquettes, même fonctionnement (plusieurs par personne,
    section de la barre latérale, groupe du Filter, boîte de la fiche, renommer, couleur,
    supprimer, sélectionner, couleurs d'une organisation partagées). Gardés dans
    `Contact::trades` ; côté appli, une clé `trade:<nom>` les fait passer par le code des
    étiquettes (`contact_labels::{TRADE, has, tags_mut, name_of}`), couleurs comprises.
    Import : colonne « Trade », « Métier », « Skills » ; fusion de doublons : réunis.
    Colonne « Trades » de la liste cachée par défaut (Columns) : une colonne visible de plus
    élargissait la liste des coffres déjà réglés.
  - Champs : E-mail et Phone toujours là (une boîte vide ajoute la première ligne) ; tout autre
    champ vide disparaît, contacts existants compris (lignes vides retirées à l'ouverture
    d'un contact) ; Address, Website, Birthday s'ajoutent par « Add a field ». Pas d'Entrée :
    une boîte est gardée quand on la quitte ; Tab / Maj+Tab passent d'une boîte à l'autre (le
    nom d'un nouveau champ, puis sa valeur). « – » retire un champ de la personne ; le
    supprimer pour tous se fait dans Columns. Métiers et étiquettes en bas de la fiche, sous un
    trait.

- **D-261 (14/12/2026, maquette 79c validée) — « Sync my Private Data » dans Settings › Accounts.**
  La ligne « Sync & backups / Use / Open » d'un compte devient un interrupteur : allumé, le
  coffre est gardé dans ce compte (rôle écrit à côté : « main place » ou « copy », « partial » si
  des groupes sont laissés) ; l'éteindre retire une copie aussitôt, la place principale après
  confirmation (`ConfirmAction::StopMainSync`). Rien n'est effacé dans le compte (l'effacement
  reste dans Sync & backups). Allumé sur un compte de calendrier : `vault_to_account` ; sinon
  Settings › Sync & backups.
- **D-262 (14/12/2026, maquette 80a validée à 15:45) — « +N » d'un jour trop plein.**
  Semaine sans heures et mois : quand les cartes d'un jour dépassent sa hauteur, la dernière
  place montre « +N » (comme Teams) ; un clic ouvre la liste du jour par-dessus la vue (cartes
  entières, défilement, Échap / clic ailleurs / ×), sans changer de vue. Mesure à l'image
  (`AgendaUi::rooms`, nombre de cartes qui tiennent, cumulé carte par carte), redessin quand il
  change. Remplace « +N more » du mois, qui ouvrait la vue Day.
- **D-263 (14/12/2026, demande de 15:47) — Clic sur une notification.** La ligne de la cloche
  ouvre son sujet : invitation, réponse, rappel, ajout → le calendrier au jour, détail de
  l'événement ou de la tâche ; renouvellement → l'élément (Health) ; mention → la page ;
  organisation déplacée → Settings › Organization. Les boutons de la ligne (Accept, ×…) gardent
  leur action seule.
- **D-264 (14/12/2026, maquettes 80b et 80c validées à 15:45 ; option B choisie à 16:37 à la
  place de A) — Champs visibles, champ à remplir.** Le nom d'un élément, d'un contact (avec
  poste et société) et le titre d'un événement ou d'une tâche ont un trait pointillé dessous au
  repos ; sous le pointeur, leur boîte en couleur d'accent (1 px) ; en saisie, l'anneau
  d'accent du champ (`ui::in_place`). Plus de texte nu qui ne montre pas qu'on peut écrire ; une même taille pour ces titres (15 px, `TEXT_LG`, demi-gras),
  le titre du formulaire garde ses 20 px (demande de 17:03). Un champ obligatoire vide : contour et triangle orange
  (`ui::needed`, `ui::needed_icon`, info-bulle « Needed: … ») — nom d'un élément, d'un contact,
  titre d'une page ; dans le formulaire, seulement après Create / Save sans titre (pas sur un
  formulaire qu'on vient d'ouvrir), le clavier va au titre. Titre de page : triangle seul, pas
  de boîte (titre de document).

- **D-265 (14/12/2026, demande de 16:43) — Projet d'un événement ou d'une tâche.** La ligne
  « None » quitte la liste : le projet choisi, recliqué, est retiré ; sous le pointeur sa coche
  devient × (« Remove the project »). Une recherche montre d'abord les plus probables
  (`page_blocks::projects_ranked` : numéro exact, nom exact, nom qui commence par la recherche,
  mot qui commence par elle, numéro qui commence par elle, le reste ; à rang égal le projet
  choisi puis le dernier changé) ; « New project » vient en dernier. Entrée prend le premier.

- **D-266 (14/12/2026, demande de 16:56) — Numéro d'un nouveau projet laissé vide.** Une ligne
  nouvelle d'un tableau (nouveau projet du formulaire, « New » du tableau) ne reçoit plus le
  champ « No. » (`no`, numéro de dossier) du dernier plus un : il reste vide, à remplir. Un
  champ de sorte ID (D-168) se numérote toujours seul.

- **D-267 (14/12/2026, demande de 17:19) — Copie depuis Quick Access d'un élément verrouillé.**
  Copier un code 2FA (ou un mot de passe) d'une partie verrouillée depuis Quick Access ramenait
  la fenêtre de Cleis devant avec la carte « Unlock to copy … ». La copie se demande maintenant
  comme un remplissage (D-232) : Windows Hello / Touch ID seul, ou la petite fenêtre (PIN, mot de
  passe) sur l'appli de devant ; `PartWait::Copy::fg`, `copy_of_from`. Une copie faite dans la
  fenêtre de Cleis garde la carte de la fenêtre.
- **D-268 (14/12/2026, demande de 17:19) — Ouverture avec la session.** Réglage déjà allumé
  par défaut, mais l'entrée « Cleis » de `HKCU\…\Run` sur le PC pointait vers un programme
  d'essai du runner de la CI (`…\out\e2e-….exe --background`), écrit par un essai lancé sous
  le compte de l'utilisateur : Cleis ne démarrait plus avec la session. Seul le programme
  installé (`Cleis.exe`, `Cleis.app/Contents/MacOS/Cleis`) s'inscrit désormais
  (`tray::installed_program`) ; la version installée réécrit la bonne entrée à son ouverture.

- **D-269 (15/12/2026, demande de 10:53, pour la 0.4.8) — Colonne Trades montrée par défaut.**
  Trades est visible et suit Labels (`default_contact_columns`). Un coffre qui a enregistré ses
  propres colonnes reçoit à la lecture les colonnes de base qui lui manquent
  (`column::with_new_contact_builtins`, appelée par `Vault::contact_columns`), placée après
  la colonne qui la précède parmi celles de base, avec sa visibilité par défaut : la 0.4.7 ne
  donnait pas du tout la colonne Trades aux coffres existants. Les essais cliquent une ligne de
  contact près de son bord gauche (`contact_click`) : la table, plus large que la fenêtre
  d'essai, passe sous l'inspecteur ouvert.

- **D-270 (15/12/2026, demande de 11:21) — Sous-sections des réglages par groupe.** Une page
  faite de plusieurs parties (Security : compte puis Devices ; General : préférences, Navigation,
  Shortcuts ; Organization : profil, Server, Sync & backups ; People : Members, Spaces ;
  Security de l'organisation : politique, Encryption) liste chaque partie après la première
  comme une seule sous-section, du nom de sa tête : ses cartes n'y sont plus listées. Une carte
  de la première partie reste une sous-section. `page_heading` prend le titre anglais et, pour
  une tête de partie, ouvre une place de groupe (`subs::head_slot`) ; les cartes qui suivent
  sont regroupées (`subs` : `heads`, `grouped`). La partie « Keyboard shortcuts » s'appelle
  Shortcuts. Chaque sous-section a son icône, titres traduits compris (`i18n::english_of`,
  titres faits d'un nom : « Signed in to … », fournisseurs, « Locking … »).
- **D-271 (15/12/2026, demande de 11:21) — Réglages verrouillés avec les onglets.** Cleis
  verrouillé par parties (Tabs) verrouille aussi Settings › Security, Accounts et Sync &
  backups (`settings::LOCKED_WITH_PARTS`, `page_locked`) : la page montre la carte de
  déverrouillage des parties (`parts::card`, id `settings-locked`), la navigation un cadenas.
  Ouvrir depuis l'une de ces cartes ou depuis un onglet ouvre le tout (même `parts_locked`).
- **D-272 (15/12/2026, maquette 81a validée à 11:21) — Dossier d'un élément depuis
  l'inspecteur.** La ligne sous le nom montre le dossier (organisation ou My vault › dossier ;
  My vault seul pour son propre dossier) et ouvre une liste (`screens/folder_pick.rs`) : champ
  de recherche, dossiers groupés par organisation et coffre (ceux où le membre peut écrire ;
  l'élément d'une organisation y reste, audit L-2), le dossier actuel coché, nombre
  d'éléments, ↑ ↓ et Entrée (`KeyNav`). Un nom absent propose « Create “…” in … » (My vault
  pour un élément personnel ; l'organisation montrée pour qui peut ajouter un espace,
  `org_new_space_quiet`) et y met l'élément. Les lignes « Move to … » du menu « … » sont
  retirées. Le nom et la ligne du dossier commencent au même bord (la boîte du nom dépasse à
  gauche).

- **D-273 (15/12/2026, maquette 81b validée à 11:21) — Listes des étiquettes et des métiers.**
  Labels + et Trades + ouvrent une liste de toutes les étiquettes (ou métiers), celles du
  contact cochées ; un clic met ou retire (la liste se ferme, comme avant). Le champ du haut
  filtre ; un nom absent donne une ligne « Create “…” » placée en premier, qu'Entrée prend
  (`KeyNav` ; tapé puis Entrée avant que la liste soit redessinée : le nom lui-même,
  `KeyNav::is_for`). Huit lignes, puis la liste défile. Au survol, « … » (22 px, fond gris) et le
  clic droit ouvrent le menu de l'étiquette déjà présent dans la barre latérale (Rename,
  couleur, Show only, Select its contacts, Delete) ; double-clic ou Rename renomme sur place
  dans la liste (la barre latérale ne montre pas la boîte en même temps).

- **D-274 (15/12/2026, demande de 11:40) — Tâches en retard : deux jours ouvrés.** My Tasks ne
  montre sous Overdue que les tâches dont le dernier jour tombe dans les deux derniers jours
  ouvrés (week-ends non comptés, `work::working_days_back`) ; une ligne « See all (N) » montre
  les autres, puis « Show the last two working days » les replie (`AgendaUi::all_late`, compte
  `late_hidden`).

- **D-275 (15/12/2026, demande de 11:40) — Carte survolée, copie des blocs, Ctrl+Z d'une
  ligne.** Une carte du calendrier sous le pointeur prend sa couleur : bord à 50 % et fond un peu
  plus teinté (`card_hover`), moins que la carte ouverte à droite. Un rectangle de sélection
  fini rend le clavier à la fenêtre (`marquee::end_in`) : Ctrl+C copie alors les blocs choisis
  dans le presse-papier du système (Markdown), comme Suppr ou Ctrl+D. Ctrl+Z dans la boîte d'une
  valeur ouverte et pas encore changée (le titre d'une ligne qui vient d'être ajoutée) est le
  Ctrl+Z du tableau : la boîte se ferme, la ligne repart (`lib_table::cell_text`).

- **D-276 (15/12/2026, maquette 82a validée à 12:13, remarque de 12:15) — Métiers et
  étiquettes d'un contact ; marques de couleur.** En bas de la fiche, Trades puis Labels : deux
  lignes au plus (largeur estimée des puces, 5,8 px par lettre), le reste derrière « +N » ; un
  clic sur le titre (ou sur +N) déroule tout, un autre replie (`ContactsUi::tags_open`) ; le
  nombre et la flèche ne se montrent que s'il y a quelque chose à replier. La croix ne prend plus
  de place à côté de chaque puce : un rond de 16 px sur son coin, au survol. Une puce glissée
  sur l'autre boîte change ce nom d'étiquette en métier (ou l'inverse) sur tous les contacts
  qui l'ont, couleur comprise (`DraggedTag`, `rename_contact_label`, un Ctrl+Z) : une retouche
  rapide des étiquettes, qui prépare les contacts synchronisés d'une entreprise (leurs
  catégories arrivent en étiquettes). Les points de couleur (étiquettes, métiers, calendriers,
  comptes, choix d'un tableau) deviennent des barres arrondies 12 × 7 (`ui::colour_mark`) ; les
  points d'état (en ligne, non lu, ton) et les pastilles des palettes restent ronds.

- **D-277 (15/12/2026, maquette 81c option A choisie à 11:21) — Carte ouverte du calendrier
  modifiée sur place.** Le titre et les notes se tapent dans la carte (trait pointillé de 80b,
  enregistrés en quittant la boîte ou par Entrée pour le titre ; un titre vidé reprend
  l'ancien). Chaque ligne (tâche : Assignees, When, Project, Repeat ; événement : When,
  Calendar, People, Where, Repeat) est grise sous le pointeur avec un crayon, cerclée d'accent
  ouverte, et montre dessous le contrôle même du formulaire : le formulaire est ouvert sans être
  dessiné (`WorkForm::inline`, `form_dialog(…, inline: true)` ne rend que ce contrôle).
  Repeat et Project s'enregistrent au choix ; When et People par ✓, Entrée ou un clic à côté de
  la carte (`down_in_detail` lu par l'écouteur de la page) ; Échap annule. L'enregistrement est
  celui du formulaire (`save_form_in`, sans fenêtre au clic à côté) : un Ctrl+Z, envoi au compte
  comme depuis le formulaire, carte gardée (nouvel id si elle change d'endroit). Le calendrier
  du jour ne s'ouvre pas tout seul sous When : posé sur une carte basse, il couvrait l'heure ;
  il s'ouvre par son bouton, placé sous l'heure. Calendar reprend le choix du clic droit
  (`move_targets`, `move_work_to`, qui garde maintenant la carte ouverte sur l'élément déplacé).
  Where est nouveau : `Event::place` (champ ajouté, vide par défaut, non écrit s'il est vide),
  `outside::place_of` / `set_place` ; pour un événement d'un compte, il est aussi écrit dans
  `outside.place` et envoyé (Graph `location`, Google `location`) ; l'empreinte ne le compte
  que s'il est tapé (les empreintes déjà envoyées ne changent pas). Un événement d'un calendrier
  en lecture seule reste comme avant (rien à modifier). La carte de My Tasks (panneau de
  droite, tâche ouverte dans la liste) n'est pas concernée. Remarque de 13:54 : la carte reste
  condensée comme avant (avec le numéro de dossier du projet, `project_no`) ; le crayon en haut
  à droite (`detail-edit`) la déroule en mode édition (`AgendaUi::card_editing`), ✓
  (`detail-edit-done`) enregistre ce qui est ouvert et la replie ; une autre carte ouverte la
  replie aussi.

- **D-278 (15/12/2026, demande de 12:52) — Lignes cochées d'un tableau.** Bouton appuyé sur la
  case d'une ligne puis glissé : toutes les lignes entre la première et celle sous le pointeur
  prennent l'état de la première (cochées ou décochées, `TableUi::tick_drag`, `tick_sweep`).
  La case donne le clavier à la page : Échap décoche tout (`close_top`), Ctrl+D duplique,
  Ctrl+C copie (titres dans le presse-papier, lignes gardées dans `TableUi::row_clip`) et
  Ctrl+V les recrée à la fin du tableau ouvert ou montré (`paste_rows`, valeurs gardées, un
  Ctrl+Z). La barre des lignes cochées monte en place à son apparition (16 px, `pick_bar`), pour
  toutes les barres de sélection (Vault, Contacts, Calendar, tableaux).

- **D-279 (15/12/2026, maquettes 81 validées à 11:21) — Formes des maquettes 81 dans Cleis.**
  Listes flottantes à coins de 9 px et lignes de 5 px (`menu_box`, `menu_item`, `RADIUS_MENU`,
  `RADIUS_ROW`) ; « ⋯ » de survol de 22 px arrondi (`ui::hover_more` : dossiers, choix d'un
  tableau, étiquettes) ; états choisis (filtre ouvert, ligne ouverte, choix d'un tableau, page
  ouverte d'un lecteur, emplacement choisi…) en accent pâle (`accent_soft`) au lieu du gris ;
  lignes de propriété grises au survol et cerclées d'accent ouvertes (carte du calendrier,
  D-277). Reste à passer écran par écran ce qui garde un gris fait à la main.

- **D-280 (15/12/2026, maquette 82b validée à 12:52) — Contact, entreprise ou nom tapé dans un
  champ Contact.** Une valeur du champ est une personne (lien au contact, icône), une entreprise
  (un nom trouvé dans le champ Company d'au moins un contact, puce d'accent) ou un nom tapé
  (pointillés). Le nom tapé s'édite sur place (`edit_cell`, `Cell::parse` accepte maintenant le
  texte pour un champ Contact) ; « Contacts… » dans la boîte ouvre la liste. La liste montre
  d'abord les entreprises (`lib_table::companies`, nombre de contacts), puis les personnes avec
  leur entreprise. Un clic sur une entreprise montre ses contacts (`company_card` : un clic ouvre
  le contact, « Show them in Contacts » cherche son nom dans Contacts, « Change… » rouvre la
  liste). L'entreprise est gardée comme texte (`Cell::Text`) et reconnue au dessin
  (`company_named`), sans nouvelle sorte de valeur (format partagé inchangé) : elle ne suit donc
  pas un renommage de l'entreprise dans les contacts (la valeur repasse alors en nom tapé).
  Pas encore porté au client de Billing ni aux personnes du formulaire de tâche.

- **D-281 (15/12/2026, maquette 82c validée à 12:52 avec remarques) — Projets qui partagent un
  numéro de dossier.** Deux lignes de tableaux de projets du même endroit (même organisation, ou
  le coffre) au même numéro (`number_in`) sont un seul projet (`page_blocks::same_project`,
  index recalculé à chaque changement de page par `LIB_GEN`, bumpé dans `Node::refresh`). Leurs
  tâches sont communes : bloc Tasks, colonne Tasks, `task_pages`. À côté du titre, le logo de
  lien seul (pas de nombre, remarque de 12:52), info-bulle « Also in … » ; un clic liste les
  autres lignes avec leur tableau, un clic sur une ligne l'ouvre. Une tâche reste rattachée à la
  ligne où elle a été créée : un numéro changé emmène les tâches de sa ligne et laisse celles de
  l'autre (pas de question posée). Lien avec Reelin par Seamline : prévu (S-05), pas codé.

- **D-282 (15/12/2026, choix de l'utilisateur à 14:34 : « GPUI sur mobile » ; maquettes 78
  validées avec les remarques de 12:52) — App téléphone en GPUI, crate `cleis-mobile`.** Un seul
  code d'interface en Rust avec l'ordinateur, sur la même pile (gpui-kit =0.11.0, gpui-pre
  0.3.14) ; écrans natifs (SwiftUI, Compose) écartés. iOS : `gpui-pre-ios` 0.3.14 (gpui_ios de
  Zed, UIKit / Metal), entrée `cleis_ios_main` (`src/ios.rs`, `staticlib`). Android : aucune
  plateforme pour gpui-pre ; celle de gpui-mobile 0.1.0 (prise sous Apache-2.0, offerte en
  GPL / AGPL / Apache) est reprise dans `crates/cleis-android` et portée sur gpui-pre 0.3.14 et
  gpui-pre-wgpu (Vulkan) : trait `Platform` à jour, contexte GPU partagé (`GpuContext`), rendu par
  `gpui_wgpu` (son moteur de rendu, son atlas et son texte à elle sont laissés) ; entrée
  `android_main` (`src/android.rs`), `NativeActivity` sans Java (`packaging/android/
  AndroidManifest.xml`, `app.matv.cleis`), paquet par `tools/local/android-build.ps1` sur le PC
  (aapt2, zipalign, apksigner, clé de débogage locale). Essayé le 15/12 sur l'émulateur du PC
  (Android 16) ; ajouts : texte tapé et clavier virtuel, zone sûre par JNI (bord à bord depuis
  Android 15), presse-papiers du système par JNI, copie marquée sensible. En attendant, `src/main.rs` lance les écrans dans
  une fenêtre d'ordinateur (390×844) : essais e2e et captures (`design/tools/mobileshots.sh`).
  Premier lot : déverrouillage (Argon2 en fond), Vault (recherche, nombre « X of N items »),
  élément (copier, révéler, code 2FA ; presse-papiers vidé après 30 s), feuilles Place et Filters
  qui montent du bas, More › Lock Cleis ; Contacts, Calendar, Library vides. Remarque de 12:52 :
  sur un écran sans les deux boutons fins (un élément ouvert), la bande se replie en s'animant.
  Thème : jetons sombres de la charte, repris par gpui-component (`theme::apply`). Les icônes et
  les polices viennent de `cleis-app` (pas de copie). Pas dans les versions livrées tant que
  l'utilisateur ne le demande pas ; magasins (99 USD / 25 USD) : non engagés.
  En suspens : plateforme Android ; Xcode sur l'iMac (App Store, licence, identifiant Apple :
  l'utilisateur) ; réarranger la maquette 78 en parcours d'utilisateur (12:52).
- **D-283 (15/12/2026, demandes de 17:01 et réponses de 17:12) — Boîte partagée sans calendriers,
  un seul admin la synchronise ; correctifs Windows ; sauvegarde qui échoue ; écriture par défaut.**
  (1) Les calendriers d'une boîte partagée (D-244 : `calendars_on`, `MailCal`, voies de Team) sont
  retirés : Graph ne les sert pas pour une boîte partagée, et leur lecture passait avant les
  contacts, si bien que son erreur arrêtait aussi les contacts. Les événements `mbox:` déjà
  gardés sont effacés à la synchronisation suivante (`mailbox::drop_mailbox_events`).
  (2) Un seul Cleis synchronise la boîte : le dernier qui l'a fait (`last_by`), un autre seulement
  après trois tours manqués (`mailbox_due`). Avant, chaque admin écrivait l'enregistrement `mbox`
  et le serveur refusait les copies des autres (« refusée par votre rôle : Rétabli »).
  (3) Mot de passe de la session Windows (D-233) : `CREDUIWIN_ENUMERATE_CURRENT_USER` seul (la
  tuile du compte ouvert) ; `CREDUIWIN_GENERIC` montrait une boîte nom d'utilisateur.
  (4) Serveur sur un PC Windows par SSH (D-78) : Windows reconnu d'abord (`cmd /c echo %OS%`,
  le shell par défaut d'OpenSSH pour Windows est cmd), installation par un `setup.cmd` déposé en
  SFTP dans `%ProgramData%\SeamlineServer` puis lancé.
  (5) Sauvegarde automatique qui échoue (« database disk image is malformed ») : le minuteur
  la relançait chaque seconde ; une heure d'attente après un échec (`Session::backup_failed`),
  un seul message.
  (6) Comptes de calendrier : lus et écrits par défaut, avec les tâches (`write_fully`, une fois
  pour les comptes déjà connectés : `CalendarPrefs::write_on`) ; les tâches vont à un seul
  calendrier, l'interrupteur Write tasks d'un compte les y déplace.
  (7) SSH injoignable (demande de 17:46) : connexion TCP faite d'abord (`nas::reach`) ; refusée,
  le message dit qu'aucun serveur SSH ne tourne et, pour Windows, où ajouter OpenSSH Server et
  démarrer le service `sshd` ; sans réponse : machine éteinte, adresse fausse ou pare-feu.
  (8) Verrouillage de l'organisation (demande de 17:46) : coupé par un admin, les autres Cleis
  s'ouvrent à l'état suivant (mise à jour en direct, D-192) ; allumé, ils se ferment aussitôt au
  lieu d'attendre leur prochaine session, sauf celui de l'admin qui l'allume
  (`org_set_policy` lui donne `pin_until`) ; onglets verrouillés changés pendant que c'est fermé :
  listes relues.
  (9) Copie vers un PC Windows qui échoue sur « Failure » seul (18:01) : le sftp-server de Windows
  rate les demandes d'écriture trop grandes (russh-sftp envoie jusqu'à 255 Kio ; bogue OpenSSH
  3109) ; tout envoi SFTP passe par des demandes de 32 Kio (`nas::put`, places SFTP), le fichier
  est nommé dans l'erreur.
  (10) Quick Access et la petite fenêtre de remplissage sur un Mac à deux écrans : ouvertes sur
  l'écran de la fenêtre en front (`macos_ax::window_display` : milieu de `AXFocusedWindow`,
  `CGGetDisplaysWithPoint`), comme sous Windows ; avant, `monitor` vide les mettait sur l'écran
  principal.
  En suspens : coffre abîmé d'un Mac de l'équipe (vérification `PRAGMA integrity_check` à
  faire chez lui) ; Quick Access sur deux écrans à essayer sur le MacBook Pro ;
  Settings en roue dentée : D-284.

- **D-284 (15/12/2026, maquette 83a-A validée à 18:46) — Settings en roue dentée en haut à droite.**
  Settings sort des onglets : roue à gauche de la photo de profil (id `tab-Settings` gardé),
  allumée tant que les réglages sont ouverts, aucun onglet n'est alors actif ; un clic ou Ctrl+,
  (nouveau raccourci `settings` d'`APP_KEYS`, modifiable dans Shortcuts) ouvre les réglages ou
  revient à l'onglet d'avant (`Session::before_settings`). Option B (roue tout à droite) écartée.
  Demande de 18:40 : Calendar, Library et Mailbox ne listent plus de sous-sections dans la
  navigation des réglages (`settings::lists_subs`).

- **D-285 (16/12/2026, demande de 22:35 « fais la syncro », choix de 23:56 : les trois chemins, la
  place d'abord) — Le téléphone ouvre et synchronise le coffre de sa place.** Le code des places
  OneDrive / Google Drive et de la connexion par le navigateur (PKCE, adresse de bouclage) sort
  de `cleis-app` dans le crate commun `cleis-places` (`cloud`, `pkce`, `DriveFolder`,
  `RemoteError`, `Version`) ; l'ordinateur le reprend sans changer de comportement
  (`cleis-app/src/cloud.rs` le réexporte, `CloudProvider::provider`, textes de l'onglet du
  navigateur par `pkce::set_pages`). Le téléphone (maquettes 78d, 78k) : premier lancement
  « Add this phone » (OneDrive, Google Drive, coffre de démo), fichier `vault.cleis` lu dans le
  dossier de Cleis du compte, mot de passe ; place dans `<coffre>.place.json`, connexion scellée
  dans le coffre (`place_secret:<appareil>`, comme l'ordinateur) ; un tour comme celui de
  l'ordinateur (lecture, `sync_with_place`, envoi si le téléphone a du neuf, trois essais sur un
  conflit d'eTag), au déverrouillage, toutes les 5 minutes et 20 s après un changement ; More ›
  Sync (où, quand, Sync now, Stop syncing), bandeau « Not synced » sur le Vault. Pas de
  nouvelle version de l'ordinateur pour ce chemin. Restent : dossier choisi (D-110) et clé
  gardée dans le compte pour un coffre sans mot de passe (D-96), organisation (serveur),
  ajout par un code scanné (demande une version 0.5 de l'ordinateur, réponse de 23:56 : « plus
  tard »).

- **D-286 (16/12/2026, suite de D-285) — Le téléphone dans les organisations par le coffre.** Le
  coffre ouvert depuis sa place porte ses adhésions (réglages `orgs` / `org`, scellés) : le
  téléphone se connecte au serveur Seamline de chaque organisation avec les clés du coffre
  (même clé de compte que les ordinateurs du membre, D-193), envoie les lignes changées de ses
  espaces, prend les autres et l'état (`push`, `pull`, `state`, comme `org::sync_job` de
  l'ordinateur) ; espaces et clés par `put_org_space`, lignes par `org_apply`. Code de
  vérification et PIN ou mot de passe demandés dans une feuille ; connexion Google /
  Microsoft d'une organisation et organisation en dossier partagé : sur un ordinateur. Calendrier
  d'une organisation : ses événements de l'équipe et ceux où l'on est, ses tâches à soi. Plus
  besoin de « Join an organization » pour un membre dont le coffre est déjà à une place ;
  l'invitation depuis le téléphone reste à faire pour un coffre neuf.

- **D-287 (16/12/2026, demande de 00:59 « ajoute tout pour le téléphone ») — Champ par champ sur
  le téléphone.** Une synchro (place comme organisation) garde entière la copie la plus récente
  d'un élément ; le téléphone garde donc, scellé dans le coffre (`phone_base:<appareil>`),
  l'élément tel qu'il était avant sa première modification depuis la dernière synchro. Après une
  synchro qui a apporté une autre copie : ce que seul le téléphone a changé y est réécrit, ce
  que seul l'autre côté a changé reste, ce que les deux ont changé différemment devient une
  question (`phone_conflicts:<appareil>`, maquette 78k « Changed on two devices », la plus
  récente d'abord, « Keep this one »). Champs comparés : nom, identifiant, mot de passe, site,
  clé 2FA, notes. L'ordinateur reste au dernier écrit (pas de base gardée là-bas) : à étendre
  si l'utilisateur le demande.
- **D-288 (16/12/2026, même demande) — Le téléphone rejoint et administre.** « Join an
  organization » au premier lancement fait un coffre neuf sur le téléphone puis rejoint avec
  ses clés (`/v1/invite-info`, `/v1/join`, comme l'ordinateur) ; depuis More, avec le coffre
  ouvert. L'adhésion est écrite telle quelle à côté des autres (JSON gardé, les ordinateurs ont
  plus de champs). Coffre dans un dossier choisi (D-110) : OneDrive parcouru sur le téléphone,
  Google par sa fenêtre de choix ; coffre sans mot de passe (D-96) : `vault.key` lu à côté et
  gardé dans le stockage de l'appli, ouverture sans rien saisir ; clé de récupération acceptée
  à l'ouverture. Admin (78h) : Members (retrait, `/v1/members/revoke` ; rechiffrement sur un
  ordinateur), Spaces, Activity (`/v1/log/query`), Requests (clés des espaces que le téléphone
  tient, enveloppées pour la nouvelle clé d'un membre, `/v1/grants` ; espaces réservés laissés à
  leur propriétaire, D-207). Partage d'un élément : une copie dans un espace que le membre ouvre.
  Pas de code affiché des deux côtés pour approuver un ordinateur : le serveur n'a pas d'échange
  de code de ce genre (78h le montrait ; à concevoir avec Seamline si voulu).

- **D-289 (16/12/2026, demande de 11:03) — Un compte garde ses choix ; rien d'un compte n'y
  retourne ; plus de calendriers d'autres personnes.** Un compte déjà listé, reconnecté (par la
  connexion du coffre qui demande aussi les calendriers), garde ses réglages : ni « Read and
  write » remis, ni « Use it for » montré ; un calendrier nouveau d'un compte Off reste Off
  (`adopt`, `relist`). Un événement copié dans Cleis quand le calendrier d'un compte part
  (« Copy into Cleis calendar ») porte `Event::kept` et n'est jamais écrit vers un compte ; ceux
  copiés puis écrits avant (deux fois dans Outlook) sont retrouvés à chaque lecture (même titre,
  jours, heures qu'un événement du compte) : copie supprimée dans le compte, événement Cleis
  effacé (`drop_written_twice`). Le calendrier d'une autre personne n'est plus pris (remplace
  D-249, D-256 pour la lecture) ; un calendrier ajouté par le compte (jours fériés,
  anniversaires, calendrier ajouté dans Teams) est lu avec les siens, jamais partagé comme le
  sien (D-258 gardé).

## En suspens
1. ~~Serveur de l'entreprise : système~~ (D-63 : tous).
2. Safari : résultat de l'essai (D-34), puis adhésion Apple ou non.
3. Validation de l'étape « mot de passe maître » du premier lancement (D-45).
4. ~~Enregistrement des applications OAuth (Microsoft, Google)~~ (D-103, D-104 : Microsoft
   Cleis-Sync et client Google « Desktop » publiés, pages `https://matv.app/cleis/` et
   `https://matv.app/cleis/privacy/` construites par Revel) ; essais réels sur Windows validés le 27/11.
5. Essai du remplissage sur un Mac (Windows validé le 25/11/2026).
6. Code d'invitation court (8 caractères, maquette 03) : demanderait un échange PAKE (D-59).
8. ~~Essai de Windows Hello et Touch ID~~ (retirés, D-71).
7. ~~Méthodes de connexion par e-mail, SMS, Google, Microsoft~~ (D-64 ; restent à essayer avec
   un vrai compte SMTP, une passerelle SMS et des clients OAuth de l'organisation).
9. ~~Onglets de coffre~~ (D-69). L'essai à deux serveurs réels n'est pas demandé pour l'instant.
10 à 14. ~~Choix de fin d'audit~~ (D-71).
15. ~~Format monétaire régional en français~~ (D-183 : `69,99 €`).
17. ~~Agenda Outlook / Teams~~ (D-163) et Google (D-165) ; droits déclarés sur l'écran de
    consentement (18/12/2026) ; reste la vidéo de démonstration demandée par la vérification de
    Google (utilisateur).
16. ~~Signature des paquets de mise à jour (D-74)~~ (clé créée par l'utilisateur, 18/12/2026).
18. ~~Maquettes de cohérence~~ (D-184) ; ~~déplacement d'une organisation~~ (D-185, serveur →
    serveur).
19. ~~Filtres des Contacts ; flèches dans People / Project du formulaire~~ (D-184 : menu Filter
    des Contacts — Favorites, With a birthday, With an e-mail, With a phone, étiquettes —, et
    `KeyNav` dans les deux menus du formulaire).
20. ~~Déplacer une organisation vers ou depuis un dossier partagé (D-185)~~ (fait, confirmé
    par l'utilisateur le 18/12/2026).
22. ~~Facturation (D-245)~~ : abandonnée dans Cleis (18/12/2026), elle passe par Reelin ; le
    code des écrans Billing encore compilé (D-251) est à retirer.
21. ~~Essais de fenêtre de l'appli sur macOS (D-188)~~ (faits, confirmé par l'utilisateur le
    18/12/2026).
23. Sign-in methods (Settings › Server : Microsoft, Google…) : l'utilisateur va changer cette
    fonction (18/12/2026) ; rien à y toucher d'ici là, ni à l'étendre.
24. Coffre abîmé d'un Mac de l'équipe (15/12/2026, commandes données) : repris lundi 21/12.
25. **Signature stable sur Mac** (demande du 25/12/2026, pas urgent). Signées ad hoc
    (`mac-package.sh`), les versions n'ont pas d'identité commune : l'autorisation Accessibilité
    est à refaire à chaque version (− puis +), bien que Cleis reste affiché comme autorisé
    (D-117, D-189, D-192). Prévu : un certificat de signature auto-signé, toujours le même,
    créé et gardé par l'utilisateur sur l'iMac (jamais dans le dépôt), `mac-package.sh` signe
    avec ; vérifier que deux versions de suite ont la même exigence désignée
    (`codesign -d -r-`), puis une vraie mise à jour où le remplissage reste actif. Une dernière
    autorisation à redonner sur chaque Mac. Ne retire pas « Ouvrir quand même ».
26. **Autorisation du remplissage sous macOS 27** (25/12/2026, pas urgent ; maquette d'abord). La
    liste a changé de nom : « Device Control and Data Access » (27.0 à 27.2), « System & App
    Protection Override » (27.3, appli à ajouter avec +, niveau d'accès à choisir). La carte et
    les messages de Cleis disent encore « Accessibility ». À essayer en 27.3 : l'adresse ouverte
    par Allow (`ACCESSIBILITY_PANE`) et l'accès limité à des applis choisies.
27. **Doublons à l'import des mots de passe** (01/01/2027, à faire, pas urgent ; l'utilisateur fait
    attention en attendant). Essayé sur la 0.5.9 : `import_csv::already_there` compare espace, nom
    et identifiant, avec l'espace d'arrivée (`import::review`, avant que les dossiers du fichier
    soient appliqués par `run_import`). Pas vus : un élément rangé dans un autre dossier (défaut),
    le même site et le même identifiant sous un autre nom, deux fois la même ligne dans le
    fichier ; un mot de passe différent est ignoré sans être dit. Deux étapes possibles :
    a) comparer avec tous les dossiers, l'adresse et l'identifiant, et les lignes du fichier entre
    elles (écran inchangé) ; b) maquette d'abord : liste avant l'import (nouveaux, identiques, mot
    de passe différent : garder l'ancien, prendre le nouveau, garder les deux).
- **D-290 (16/12/2026, demandes de 11:03 à 12:11) — Stack, appareils oubliés, couleurs fusionnées.**
  Library s'affiche Stack (Carnet en français) : les clés, ids et enregistrements gardent
  Library ; l'anglais affiché autrement que sa clé vient de `i18n/en.json` (lu aussi par le
  téléphone). Forget d'un appareil (demandé d'abord) le garde marqué `Device::forgotten` : à sa
  synchro suivante il revient au premier lancement et efface ses fichiers du coffre
  (`erase_if_forgotten`, toutes les 5 s au dessin ; jamais en démo). Les couleurs d'étiquettes
  d'une organisation (`clabel`) ne se remplacent plus en bloc : la copie écartée par une synchro
  attend dans `merges` et se fusionne étiquette par étiquette (`take_label_merges`). Offline
  access Off (les espaces n'ouvrent qu'une fois le serveur joint), Ask to unlock après 1 minute.
  macOS : plus de ⌘, pour les réglages ; les deux raccourcis par défaut se lisent ⌥⇧Espace et ⌥A
  (`hotkeys::on_this_computer`, les préférences partagées avec les PC gardent leur valeur).
  En suspens (maquettes 84 à valider) : + New dans chaque onglet, Sync devices / Sync server,
  vues du calendrier et mode fractionné, flèche au survol, clic droit sur les onglets,
  Settings › Accounts refait, fin de My calendar et de Team planning (transfert).
- **D-291 (16/12/2026, maquettes 84 validées à 12:43, 12:54 et 13:02) — Lot 84.**
  + New dans la barre de chaque onglet (`main::tab_new`). Clic droit sur la barre des onglets :
  les montrer ou les masquer (`CtxTarget::Tabs`, l'onglet montré reste) ; plus de vue Time.
  Avec une organisation à serveur, Sync now devient Sync devices (places, comptes, contacts des
  comptes) | Sync server (chaque serveur, sa boîte). Une ligne qui se déplie montre son icône ;
  au survol la flèche la remplace, encadrée sous le pointeur (`ui::fold_slot`,
  `sidebar::fold_icon` avec `kids`) ; plus de flèche dans la marge ; une ligne sans enfant (un
  dossier média vide) garde son icône sans cadre. Calendrier : la période en un bouton à menu
  (Day, Week, Month ; Work week retiré à 13:44, le filtre règle les week-ends), Split view par
  personne ou par groupe (`agenda::Pane`, `split_panes`, `shown` filtré par `AgendaUi::pane`
  pendant le dessin d'un volet ; un nom de People amène son volet au milieu,
  `split_focus`), Time scale 15 / 30 / 60 min (`hour_h()` remplace `HOUR_H`). Settings ›
  Accounts : la puce Default marque le calendrier des nouveaux événements et des tâches
  (`outlook::default_calendar`, `accounts::make_default`) ; New events go to, Write tasks,
  Copy into Cleis calendar et Contacts' calendars retirés ; le formulaire ne change plus
  Default. Contacts d'un compte Off / Read / Read and write, Into, Its folders : un
  enregistrement `mbox` personnel `acct:<fournisseur>:<adresse>` (`account_contacts.rs`, la
  synchro des boîtes, `mailbox::apply_outs`), jamais dans les contacts de l'organisation.
  My calendar et Team planning (84g) : à l'ouverture, un dialogue déplace leurs événements
  (`screens/transfer.rs`, une destination par ligne, Later) ; My calendar peut rester comme
  calendrier Cleis ; chacun déplace ce qu'il a créé dans Team planning ; plus de Team Planning
  dans le panneau. Calendriers Cleis : le premier (local) et d'autres (`CalendarPrefs::cleis`,
  `Event::cal`), renommés dans Settings › Calendar, qui liste les comptes et ajoute Microsoft,
  Google ou un calendrier Cleis. Retirés à la demande de 14:30-14:36 : My calendar on other
  screens et Show weekends dans Settings › Calendar, la recherche du calendrier (Ctrl+F y ouvre
  la recherche partout).
  En suspens : approbation d'un téléphone depuis l'ordinateur (code scanné, version 0.5 du
  téléphone) sans maquette côté ordinateur ; partage d'un calendrier de compte encore réglé
  dans Settings (pas de clic droit sur ses lignes).
- **D-292 (16/12/2026, demande de 15:22, maquette 85a validée à 15:35) — Partage d'un calendrier
  de compte au clic droit ; groupe replié ; trait des noms ; téléphone ajouté.**
  Ce que les membres voient d'un calendrier de compte se règle par son clic droit (What members
  see…, `cx-out-share`, ouvre le menu de partage), plus dans Settings › Calendar. Replier un
  groupe « même nom » du Vault ou des Contacts ferme l'élément ouvert s'il est dans ce groupe
  (`deselect`), puis replie. Le trait pointillé d'un nom tapé sur place (`ui::in_place`)
  commence sous le texte (12 px), plus au bord de la boîte.
  Téléphone (85a) : Settings › Devices › Add a phone montre un code de 16 caractères (et son QR)
  valable 5 minutes pour un téléphone ; le téléphone trouve l'ordinateur sur le Wi-Fi, les deux
  montrent trois mots, l'ordinateur approuve ; le coffre part chiffré pour une clé propre au
  téléphone, avec la place où il est gardé. Codé après la 0.5.0 (demande de 15:38 : la version
  d'abord), pour la version suivante. Échange (`cleis_places::pair`) : code de 80 bits en base32
  de Crockford ; balises UDP de l'ordinateur vers le port 47633 (identifiant tiré du code, qui
  ne le révèle pas), le téléphone se connecte en TCP au port qu'elles annoncent (le QR donne
  l'adresse directement) ; chaque message scellé (AES-GCM) par une clé tirée du code par
  Argon2id (plancher OWASP) puis HKDF (`derive_master_key`) ; trois mots (liste de 256, non
  traduits) tirés du hachage de l'échange ; le coffre (copie `copy_to`, ligne du téléphone
  écrite avant) part par `seal_to` vers la clé X25519 du téléphone, avec la clé qui l'ouvre là
  (`seal_for_device`) et la place OneDrive / Google Drive et sa connexion ; 20 codes faux et
  l'ordinateur cesse d'écouter. Téléphone : PIN propre (`derive_pin_key`, fichier
  `<coffre>.pin`, 5 essais puis le mot de passe) ou le mot de passe ; un coffre sans mot de
  passe garde sa clé à côté (D-96).
  En suspens : caméra du téléphone (lecture du QR : API Android par JNI à écrire ; le cadre
  ouvre la saisie du code) ; Face ID / empreinte (BiometricPrompt, LocalAuthentication : non
  proposés tant que le code natif n'existe pas) ; le secret du PIN du téléphone n'est pas encore
  scellé par le système (Keystore / Keychain), seulement dans le stockage privé de l'appli.
- **D-293 (16/12/2026, demandes de 17:01 à 17:42, maquette 86 validée à 17:22) — Barre latérale
  du calendrier dans l'ordre choisi, synchro en couleur, Stack, 0.5.1.** Calendars réunit les
  calendriers Cleis puis chaque compte et ses calendriers (`agenda_org::calendars_section`,
  `outside::account_rows` ; le ⟳ des comptes passe dans sa tête) ; plus de tête Accounts.
  Glisser une personne ou un groupe (poignée au survol, `dnd::DraggedSide`, `side_drop`) change
  `people` / `groups`, donc l'ordre de Split view ; glisser une tête change
  `CalendarPrefs::side_order` (`side_order`, `side_head`). « only » à gauche de la croix ;
  retirer la personne montrée seule l'éteint. Le filtre porte une marque (`cal-filter-mark`)
  quand Events ou Tasks est décoché (16/12 : l'utilisateur ne voyait plus ses événements,
  Events décoché sans signe). Crayon de la barre latérale retiré (lecture / écriture seulement
  dans Settings › Accounts, 17:18). Messages de synchro : `Session::toast_tone` (vert « Devices
  synced », « Server synced » par `server_sync_wanted`, rouge l'erreur), les autres gris.
  Stack : Private à part (28 px, trait, teinte), repli animé des sections et des pages
  (`fold_section`, `toggle_node` marque `fold-tree-kids-…`). Flèche d'une ligne dépliable :
  fond gris pâle au survol, plus de contour (`ui::fold_slot`). Croix d'étiquette dans la zone
  de survol de la puce (marge négative). Split view : bande de 6 px entre deux volets
  (`PANE_GAP`), molette de côté quand le volet sous le pointeur ne défile plus (poignées par
  volet `MONTH_KEYS`, `HOURS_KEYS`). Barre de défilement : `track_active` = `track_hover`.
  Time scale 60 par défaut (`time_scale`, l'ancien `scale` de la 0.5.0 n'est plus lu). Into et
  Its folders retirés (menu en double). Publication aux membres : un événement d'un
  calendrier absent de la liste ou éteint n'est plus publié (« <calendrier> OFF » sous un membre sur un
  Mac neuf, 17:37).
  En suspens : vérifier chez un membre, après la 0.5.1, que ces jours disparaissent ; sinon ce
  sont des copies gardées dans Cleis (`Event::kept`) à effacer chez lui.
- **D-294 (16/12/2026, suite de 17:42 « continue ce qu'il manque sur le tel ») — Caméra du
  téléphone pour le QR de l'ordinateur.** Android : Camera2 du NDK (`libcamera2ndk`) vers un
  `AImageReader` YUV 1280 × 720, plan de luminosité seul (`cleis_android::android::camera` :
  `permitted`, `ask`, `start`, `stop`, `latest`), sans code Java (l'activité reste une
  `NativeActivity` ; la permission CAMERA est demandée par `requestPermissions` et relue toutes
  les 100 ms, l'activité n'entendant pas la réponse). Lecture du QR par `rqrr` (MIT / Apache)
  dans `cleis_places::pair::read_qr`, portable et essayée sur Linux ; seul un texte accepté par
  `parse_scanned` est retenu. Côté appli (`cleis-mobile/src/scan.rs`) : la caméra tourne tant
  que le premier écran est montré (`follow_scan` au dessin), l'image (carré du centre, mis
  droit selon l'orientation du capteur) dans le cadre avec ses quatre coins, la lecture sur un
  fil à part (demi-taille d'abord) ; le code lu ouvre la saisie remplie et continue (adresse
  du QR : pas de balise à attendre). Refus ou pas de caméra : le cadre pointillé ouvre la
  saisie. Essais : `MobileApp::camera_stand_in`, `computer_qr_read_by_the_camera` ; démo
  `--pair camera`.
  Écartés : ML Kit / Google Code Scanner (services Google, Gradle et code Java dans l'APK).
  Émulateur (16/12, 19:00, APK `3445134`) : la question CAMERA s'affiche, la permission
  donnée la caméra s'ouvre (flux YUV 1280 × 720, livraison des images commencée), sans
  plantage ; l'écran de l'appli reste noir sur cet émulateur, avec l'APK d'avant aussi
  (`33d9c79`) : rendu de l'émulateur, pas la caméra.
  En suspens : essai sur un vrai téléphone (image dans le cadre, QR lu) ; Face ID /
  empreinte (BiometricPrompt demande une classe Java de rappel : petit `classes.dex` à
  construire par `d8`, à décider) ; secret du PIN dans le Keystore (JNI seul possible).
- **D-295 (17/12/2026, demande de 01:55 « tu peux faire le Java, finis complètement le
  téléphone puis fait un premier build en local seulement ») — Lot natif du téléphone
  (Android).**
  - **Java dans l'APK** : `packaging/android/java/app/matv/cleis/` compilé par `javac`
    (`-source 8`, contre `android.jar`) et `d8` (`--min-api 28`) dans `android-build.ps1`
    (`aapt2 link --java` donne `R.java`) ; l'activité devient `CleisActivity` (toujours une
    `NativeActivity`, `launchMode="singleTask"`). Rust → Java : `cleis_android::android::bridge::call`
    (méthode publique de l'activité, textes en UTF-16) ; Java → Rust : `Native.call(json)` →
    `Java_app_matv_cleis_Native_call` → `cleis_native_call` (défini par `cleis-mobile`,
    `native_calls.rs`). Côté appli, tout passe par `MobileApp::java` (`native::Java`, un faux
    dans les essais).
  - **Empreinte (78a)** : Security › Open with › Fingerprint ; une clé propre au téléphone ouvre
    le coffre (`seal_for_device`), elle-même scellée par une clé du keystore liée à
    l'empreinte (`setUserAuthenticationRequired`, oubliée si une empreinte est ajoutée) dans
    `<coffre>.bio` ; l'écran verrouillé la demande en s'affichant, le mot de passe reste
    dessous. Approuver un ordinateur (78h) demande l'empreinte quand elle est allumée.
  - **Keystore** : le secret du PIN (`PinFile::secret_ks`) scellé par une clé du keystore sans
    empreinte ; le fichier copié hors du téléphone n'ouvre plus rien. Les anciens fichiers
    (secret en clair) restent lus.
  - **Remplissage du système (78b)** : `CleisAutofill` (service d'autofill) propose « Cleis »
    sur un formulaire de connexion ; le toucher ouvre `FillActivity` (empreinte ou mot de
    passe), le coffre est ouvert par la bibliothèque Rust le temps de lire les éléments
    correspondants (`cleis_core::autofill::rank`, adresse de la page ou paquet de l'appli),
    puis refermé. Aucun identifiant n'est connu du service avant ce toucher.
  - **Widget 2FA (78b)** : `CodesWidget` liste au plus quatre favoris à clé 2FA (noms seuls) ;
    un toucher passe par `FillActivity` (empreinte) qui montre et copie le code.
  - **Rappels (78c)** : les rappels des deux semaines à venir (événements et tâches à heure)
    remis au Java à chaque ouverture et synchro (`kept.rs`, `Store`, scellés par le keystore),
    alarmes `AlarmManager` (exactes jusqu'à Android 12, à la minute près ensuite sans permission
    spéciale), replacées au redémarrage ; texte masqué sur l'écran verrouillé (78h). La
    permission de notifier est demandée une fois quand un rappel existe.
  - **Noms sur les appels (78l)** : `CallScreen` (rôle « Caller ID & spam » demandé depuis
    Security) ; pour un numéro que le carnet du téléphone ne connaît pas, une notification donne
    le nom Cleis (et l'entreprise) ; l'appel passe toujours. Vérifié : un service de filtrage
    d'appels ne peut que laisser passer, rejeter ou taire un appel, pas changer le nom affiché ;
    d'où la notification. Liste des numéros (9 derniers chiffres) scellée par le keystore.
  - **Caméra pour une clé 2FA (78b)** : le bouton QR du champ « 2FA key » ouvre la caméra
    (`ScanFor::Totp`) ; un `otpauth://` lu remplit le champ.
  - **Images dans une page (78i Media)** : « + » › Media › Pictures (sélecteur d'Android) ; les
    images deviennent des fichiers de la page (morceaux scellés comme sur l'ordinateur, D-157)
    et des blocs File ; une image s'ouvre en grand.
  - **Carnet du téléphone (78l)** : Contacts › Show › Import from the phone (permission
    READ_CONTACTS) ; une personne déjà connue (même nom, numéro ou e-mail) n'est pas reprise.
  - Security montre aussi Autofill, Reminders, Names on calls (réglages du système, ouverts d'un
    toucher), seulement sur Android. Ces lignes n'étaient pas dans la maquette 78k : à valider.
  - En suspens : essai sur un vrai téléphone ; iOS (Face ID, AutoFill, Call Directory, widget)
    quand Xcode sera sur l'iMac ; ordre des actions de balayage par glisser (▲ aujourd'hui).
- **D-296 (17/12/2026, demandes de 09:31, 09:43 et 09:57 ; maquettes 87a et 87b validées à
  10:08) — Lot 87 : parties des barres latérales, Stack dans son dossier, petits correctifs.**
  - Ajouter un compte (Settings › Accounts, Calendar) : la boîte des usages (Sync my Private Data,
    Connect my calendar, My contacts) vient avant le navigateur (`start_account`,
    `CloudSignIn::account`, `CleisApp::account_choice` lu par `outlook::adopt`) ; plus de
    « Use it for » après la connexion. Reconnecter un compte connu ouvre le navigateur tout de
    suite (`outlook::connect`).
  - Tâches vers un compte : l'interrupteur Tasks revient (Accounts : `set-acc-tasks-<n>` ;
    Settings › Calendar : `cal-acc-tasks-<n>`, `accounts::tasks_row`, `set_tasks`), avec un
    bouton ⟳ par compte dans Settings › Calendar (`cal-acc-sync-<n>`). Cause du « je ne vois
    plus rien » : marquer un calendrier Cleis Default éteignait les tâches de tous les comptes ;
    ce choix ne touche plus les tâches.
  - Formulaire d'événement : un seul calendrier possible = libellé sans menu ; Annuler et Créer
    groupés à droite, passent à la ligne. « + New | ▾ » : la zone du menu commence au trait.
  - Réglages : General en premier (règle de l'appli, CLAUDE.md, charte). Tâche ouverte :
    second clic = repliée. Molette sur les onglets de vues d'un tableau = vue suivante ou
    précédente (`TableUi::view_wheel`, 40 px au pavé). Vue Calendar d'un tableau : cartes de
    l'onglet Calendar (`agenda::task_face`). Serveur Seamline : bouton « Check for a newer
    version », préversions comprises (`update::check_server`, `SEAMLINE_STAND_IN`,
    `sending::offer_server`).
  - 87a : trait entre les parties (personnelle, organisations) des barres latérales du Vault,
    des Contacts et de Stack ; la partie qui tient ce qui est montré sur un fond
    (`ui::space_part`, `ui::space_line`). Calendar, Health, Activity : sans parties, inchangés.
  - 87b, Stack dans son dossier, première étape (`stack_dir.rs`) : dossier `Stack` à côté du
    coffre (dossier choisi au premier lancement, sinon celui de Cleis), changeable dans
    Settings › Stack (`Location::stack`, `choose_stack_folder` déplace ce qui y est). Les
    dossiers Readable y sont écrits (page en .md avec ses sous-pages dans un dossier du même nom,
    tableau en .csv avec les pages de ses lignes, fichier tel quel), tenus à jour chaque seconde
    quand la Library change (`stack_tick`, index `.cleis/index.json` : seul ce qui a changé est
    réécrit, seul ce que Cleis a écrit est retiré, et seulement s'il n'a pas été modifié) ; un
    fichier Encrypted ouvert est copié dans `.cleis/open/<processus>`. Encrypted → Readable
    demande d'abord (`ConfirmAction::MakeReadable`).
  - Relecture (même jour) : une page .md modifiée hors de Cleis est fusionnée dans la page,
    bloc par bloc (`cleis_core::md_merge::plan` : ce qui n'a pas bougé garde son id, un texte
    changé est réglé sur place, une ligne ajoutée devient un bloc, une ligne retirée retire son
    bloc ; un bloc que Markdown ne montre pas — fichier, vue de tableau, colonnes — n'est jamais
    retiré par une modification extérieure) ; regardé toutes les 3 s (`edited_outside` :
    taille et date d'abord), message « Changed outside Cleis: merged ».
  - En suspens (étapes suivantes de D-296, dans cet ordre) :
    1. fait le 17/12 : un .csv modifié dehors relu (valeurs changées réglées par le genre de
       leur colonne, ligne ajoutée = nouvelle ligne ; une ligne retirée ne retire rien), un
       fichier modifié dehors relu à sa place (même fichier de la Library), un fichier posé
       dans un dossier de l'arbre pris dans la Library (`Edit::New`, noté `pending` dans
       l'index le temps du téléversement) ;
    2. fait le 17/12 : les octets des fichiers sortent du coffre, scellés comme avant, en
       morceaux `<Stack>/.encrypted/<2 caractères>/<id>.bin` (`cleis-store/src/pieces.rs` :
       `use_blob_dir`, `put_sealed_blob` écrit le fichier et laisse `sealed` vide,
       `blob_bytes` lit l'un ou l'autre) ; les morceaux déjà dans un coffre sortent 16 par
       seconde (`externalize_some`). Les sauvegardes (`copy_to_place` sans `apart`) et ce qui
       part au serveur (`org_dirty`) remettent les octets dedans ; une synchronisation par
       fichiers séparés (`files_plan`) les lit dans le dossier. Changer le dossier Stack
       déplace aussi `.encrypted`. Écart avec la maquette : un fichier Readable garde son
       morceau scellé en plus de sa copie en clair (la copie en clair n'est pas la source,
       une modification dehors est relue puis rescellée). Risque : effacer le dossier Stack
       à la main perd les fichiers de cet ordinateur qui ne sont pas encore partis
       (synchronisation, serveur, sauvegarde) ;
    3. le serveur (Seamline : API de fichiers, arbre lisible côté serveur ; version de Seamline
       d'abord) et les places (OneDrive, Google Drive, NAS, SFTP : dossier `Cleis-Stack`) ;
    4. le téléphone, de la même façon.

- **D-297 (17/12/2026, demande de 10:50, maquette 88 mise à jour à 11:03, tout validé à
  11:13) — Lot 88 : Stack de l'organisation, usages de la boîte du serveur, invitations
  envoyées.**
  - 88a : Settings › <organisation> › Stack (`settings::ORG_STACK`, `lib_files::org_settings_page`),
    pour chaque membre, les choix grisés pour qui n'a pas Manage. « Spaces and folders » : les
    dossiers, et les pages ou tableaux qui en tiennent d'autres, avec leurs dossiers un niveau
    plus bas ; « At the top of Stack » : chaque page, tableau ou fichier de la racine a sa
    ligne. « New folders and pages » : la protection de ce qui est créé dans l'organisation.
    Lisible par défaut partout.
  - Où vit ce choix : l'enregistrement partagé de l'organisation déjà synchronisé et fusionné
    par date (`SharedLabels`, sorte `clabel`), sous une clé qu'aucune étiquette ne peut avoir
    (`SharedLabels::ENCRYPT_NEW`), dans l'espace de la Library de l'organisation (celui de son
    calendrier). Pas de nouvelle sorte, donc pas de version de Seamline. `space_protection`
    donne la protection d'un élément sans choix propre : celui de l'organisation, le réglage du
    compte dans Private, Lisible ailleurs.
  - 88b : My account › Stack garde le dossier Stack et Private seul (toute la racine de Private,
    tableaux compris) ; l'ancien interrupteur « Protection of a new top folder » du compte n'est
    plus montré (le réglage reste lu pour Private).
  - 88c : Connect a mailbox › un fournisseur ouvre d'abord la boîte des usages
    (`MailboxUi::ask`, `ConnectAsk`, puis `Chosen` gardé le temps du navigateur) : Organization
    contacts (Read / Read and write), Email invitations (Microsoft), Shared mailboxes en dernier
    (Microsoft ; décoché : rien dessous ; coché : une ligne par boîte, corbeille, « Add a shared
    mailbox »). Au retour du navigateur, chaque dossier de l'organisation est lié à la première
    boîte. `Mailbox::shared_more` tient les boîtes après la première, `FolderLink::from` celle
    d'un dossier (`Mailbox::at`) ; le menu Link a folder les propose boîte par boîte.
  - 88d : avec Email invitations, « Send » remplace « Send by e-mail » (application de
    messagerie) dans la boîte du code : `invite_send` → `mailbox::send_mail` (Graph sendMail
    depuis la première boîte). Seul le Cleis d'un admin peut envoyer (le jeton est scellé dans
    l'espace des admins). Google : ni invitations ni boîtes partagées (`gmail.send` est un
    droit sensible, vérification de Google).
  - En suspens : codes de deuxième étape et d'un nouvel ordinateur envoyés par le serveur seul
    (il lui faudrait le jeton de la boîte en clair) ; boîtes partagées et invitations à changer
    sans se reconnecter ; messagerie intégrée à Cleis (demande de 11:13 : plus tard, grosse
    maquette d'abord).

- **D-298 (17/12/2026, retours de 15:14 à 15:34 après la 0.5.2) — Correctifs et journal des
  installations.**
  - Mise à jour du serveur : un serveur qui ne joint pas GitHub (« GitHub: timeout: connect »)
    reçoit l'archive de Cleis (Seamline 0.5.3, S-10, `POST /v1/server-update/archive`,
    `nas::server_archive`) ; un serveur d'avant 0.5.3 le dit (mise à jour à la main une fois).
  - Installations et déplacements : même panneau de journal que la mise à jour du serveur
    (`screens/job.rs`, `Session::job`) ; Windows : chaque étape de `setup.cmd` écrite dans
    `setup.log`, relu par SFTP (« installation failed » ne disait rien) ; Unix : sortie du script.
  - Calendriers des comptes : l'heure de lecture et l'erreur ne datent plus le réglage
    (`settings::stamp_view`) : le dernier Cleis à lire reprenait les choix des autres (Tasks
    revenu à OFF, non transmis). « Read and write » allume Tasks (`write_fully`). Les tâches de
    l'organisation qui me sont données partent aussi vers le compte ; leur copie est notée dans
    mon coffre (`Session::task_copies`, réglage `task_copies`), jamais dans la tâche partagée ;
    la copie porte `transactionId` = `cleis-task-<id>` (Graph), reconnue par mes autres
    ordinateurs. En suspens : Google (pas de marque de copie : un autre de mes ordinateurs
    pourrait en refaire une).
  - Page web dans une page : elle reste active tant qu'une partie est visible ; la partie sortie
    est coupée par une région de fenêtre (Windows, `Page::clip`) ; macOS : cachée dès qu'elle
    n'est plus entière (en suspens).
  - Molette horizontale : `restrict_scroll_to_axis` sur toutes les zones qui défilent en hauteur.
  - Library : l'espace d'une organisation garde son nom et sa place au démarrage
    (`library::sections` lit les adhésions du coffre) ; fond de l'espace actif resserré comme
    dans le Vault, fond et trait 25 % plus légers partout (`ui::space_part`).
  - Fenêtre de mise à jour de Cleis au-dessus du Vault (`deferred`, priorité 4) ; bloc de code
    (et tout bloc de texte) qui garde sa hauteur au clic (`page_blocks::text_view`).

  - 16:13 : « Step 1 failed » sur un serveur Windows : l'exe de Seamline 0.5.2 demande
    `VCRUNTIME140.dll`, absent de la machine (sortie muette, 0xC0000135). Le script
    (`nas::windows_setup`) écrit le code de sortie réel et nomme ce cas ; Seamline 0.5.3 lie le
    runtime en statique (S-11).
  - 16:23-16:35 : copies des tâches en « Disponible » (`Event::free` : `showAs: free` Graph,
    `transparency: transparent` Google ; empreinte qui compte `free`, les copies déjà écrites
    repartent une fois) ; Entrée dans le titre, le lieu ou une ligne d'une carte en édition la
    referme comme ✓ ; retour visuel des synchros faites à la main (`outlook::told`,
    `read_accounts_told`, `sync_accounts_told` : calendriers, liens et contacts des comptes ;
    `mailbox_sync_told` pour la boîte de l'organisation) : « Comptes synchronisés » ou
    « Non synchronisé : compte : erreur » ; le ⟳ des comptes synchronise aussi leurs contacts.
    Mois : la bande des cartes sur plusieurs jours passe en large si aucun jour n'y perd ses
    cartes larges ni sa ligne « +N » (un jour déjà en cartes fines ne bloque plus).
  - 17:22 : vue d'un collègue. « Disponible » au lieu des titres : permission Outlook « Peut voir
    quand je suis occupé » (réglée par l'utilisateur pour toute l'organisation). Les tâches sans
    heure, écrites en journée entière à minuit UTC, s'étalaient de 1:00 à 1:00 chez un autre
    fuseau : écrites à minuit dans le fuseau de l'ordinateur (`outlook::local_all_day`, nom
    IANA, crate `iana-time-zone`), copies déjà écrites renvoyées une fois (`sent_print`).
  - 21:15-21:26 : déplacement réussi vers un serveur Windows (Seamline 0.5.3). Le panneau de
    bascule ne cochait que le Super Admin : un membre connecté à la nouvelle place depuis la
    bascule a basculé (`org_move::has_moved`, deux minutes de marge d'horloge ; la liste vient de
    la nouvelle place). Maquette 90 validée : carte « Move in progress » en haut de
    Settings › Server (Super Admin), de la bascule au dernier jour de l'ancienne place, gardée
    dans le coffre (`org_move:<clé>`, `MoveRecord`, `Session::org_moves`), repliée quand tous ont
    basculé, Move… éteint pendant ce temps ; disparaît après la date. Le suivi automatique existe
    depuis la 0.3.4 : aucune version nouvelle n'est demandée aux membres, ni à Seamline.

- **D-299 (17/12/2026, demandes de 21:45, 22:00, 22:14, 22:27 et 22:40 ; maquettes 91 et 92
  validées) — L'organisation sur son serveur seulement ; verrouillage refait.**
  - Pourquoi : l'utilisateur ne veut rien de l'organisation sur les ordinateurs des membres
    (mots de passe, contacts, Stack, rien). Option A : tout est lu sur le serveur.
  - Acté : une organisation jointe par un serveur (pas un dossier partagé, ni OneDrive / Google
    Drive) vit dans une base SQLite en mémoire (`vol`), attachée au coffre, vues TEMP qui
    réunissent `main` et `vol` (Seamline S-13). La 0.5.3 envoie d'abord ce que le serveur n'a
    pas, puis efface l'organisation du fichier (`screens/leave_disk.rs`, Close éteint tant que ce
    n'est pas fini). Octets des fichiers à l'ouverture (`/v1/pieces`). Settings › Server › Sync &
    backups refait (`screens/org_storage.rs`) : This server, Copies elsewhere (le serveur écrit
    avec les accès donnés à l'ajout de la copie), History.
  - Verrouillage (maquette 92) : Never / The whole organization / Some tabs, Unlock with, Lock
    again after (30 s à 1 j, `AccessRule::again_secs`), plus d'inactivité ni d'accès hors ligne.
    Never ne demande plus rien : au démarrage, une organisation sur serveur sans rien sur le
    disque n'est jamais demandée par l'ordinateur (le serveur répond `pin_required`). Membres :
    étiquette Blocked, Unblock.
  - Calendrier : Split view = ce qui est coché (personnes et groupes) ; clés d'animation et
    mesures des jours par volet (`in_pane`, `room_of`) ; un élément dessiné il y a moins de
    1,5 s ne refait pas son fondu (`Flip::lately`). Copies des tâches : `no_task_twice`
    (adoption par `transactionId`, doublons effacés).
  - En suspens : l'app téléphone garde encore les organisations sur le disque ; onglet Mail
    (puce Mail du verrouillage) à venir avec l'onglet.

- **D-300 (18/12/2026, retours sur la 0.5.3 et choix de l'utilisateur) — Données du serveur,
  copies sur un NAS local, Stack de l'organisation sur le serveur, canevas.**
  - Constats : la carte « Move in progress » (maquette 90) ne s'affiche que si le coffre du
    Super Admin a noté le basculement, ce qui n'existe que depuis la 0.5.3 (`45761b5`) ; un
    basculement fait avant n'a pas de carte. « Move… » d'Organization's data ouvrait
    l'assistant de déplacement du serveur (`o.ui.moving`) au lieu de changer le dossier des
    données sur le même serveur. Le chemin affiché gardait le préfixe Windows `\\?\`. Le
    dossier `Stack/<organisation>` écrit par la 0.5.2 restait sur l'ordinateur (le nettoyage ne
    partait que si un tour avait quelque chose à écrire). Les copies du serveur ne
    connaissaient que SFTP et WebDAV en `https://` (« En suspens » de D-174 jamais tranché).
  - Acté :
    - Le déplacement en cours est gardé par le nouveau serveur (Seamline), pour tout Super
      Admin, sur tout ordinateur ; la carte en est tirée.
    - « Move… » d'Organization's data change le dossier des données sur la même machine
      (Seamline : le serveur copie, se repointe, redémarre ; dialogue des disques et dossiers de
      la maquette 61) ; il n'ouvre jamais le déplacement du serveur.
    - Copies vers un NAS local, les trois voies (choix de l'utilisateur) : dossier réseau SMB
      (`\\nas\partage` + compte du NAS), WebDAV en `http://` pour une adresse privée seulement,
      WebDAV en `https://` avec le certificat du NAS épinglé à la première connexion (adresse
      tapée sans `https://`). Valable pour les copies du serveur et pour les places de Cleis
      (sauvegardes comprises).
    - Stack de l'organisation sur le serveur (étape 3 de D-296) : c'est le serveur qui écrit et
      relit l'arbre lisible dans son dossier de données (`Stack/`) ; les dossiers Readable d'une
      organisation ne sont donc plus chiffrés de bout en bout (choix de l'utilisateur : « Le
      serveur, espaces lisibles »). Les dossiers Encrypted restent scellés dans la base.
    - Canevas : celui de l'utilisateur (« Cleis — maquettes », Y9eQTWzQgwtWhrfcXAVsCM, autre
      organisation) est partagé en éditeur avec le compte de la session ; son contenu est copié
      sur le nôtre (LwQHLDxi4UBN999YJBAe6d), et chaque maquette validée ajoutée chez nous est
      reportée sur le sien.
  - Mis de côté : Sign-in methods (l'utilisateur va changer cette fonction, « En suspens » 23).
  - Fait (soir, maquette 93 validée) : rôles affichés « Admin » seulement (le rôle unique
    s'appelle encore `super_admin` dans le code). Un déplacement fait avant 0.5.5 n'a laissé
    aucune trace datée : le nouveau serveur donne `here_since` (date de son fichier, écrite au
    premier démarrage de 0.5.5, puis par `restore`) et un membre vu pour la dernière fois avant
    cette date s'est connecté ailleurs : la carte se montre sans dernier jour (`until` 0) tant
    que quelqu'un attend. Pourquoi pas l'ancienne adresse : elle n'est gardée nulle part de
    façon sûre (adresse remplacée au suivi du 410). Les copies http passent par
    `seamline_net::is_private_host` des deux côtés. `smb` 0.13 apportait une version vulnérable
    de `rsa` (RUSTSEC-2023-0071) et faisait redescendre `russh` : `sspi` copié dans Seamline
    (`vendor/sspi`, S-14) et pris par `[patch.crates-io]` ici aussi.

- **D-301 (18/12/2026, demande de l'utilisateur) — Numéros de dossier tenus par Reelin ;
  calendrier.**
  - Option B de Reelin acceptée côté Cleis : Reelin détient les dossiers et leurs numéros. Le
    moment venu, la colonne « N° » des tableaux de projets de Cleis propose les numéros de
    dossier de Reelin, comme la colonne Contact propose les contacts (D-280) ; un numéro absent
    se tape à la main et se montre en pointillés (dossier inconnu de la base). Rien n'est codé :
    il faut d'abord une lecture des dossiers de Reelin par Cleis (espace et format à convenir,
    S-05 de Seamline pour le numéro commun).
  - Calendrier : la case d'un groupe se coche et se décoche aussi en Split view (le nom amène son
    volet) ; la vue Team cache un groupe décoché ; avec les heures, la bande des tâches sans
    heure montre ce qui tient puis « +N » (mesure par jour, `rooms` en clé négative), et une
    carte courte garde son titre. Maquettes 94 (personnes rangées par groupe) et 95 (poignée de
    la bande, journée entière) en attente de validation.
- **D-302 (18/12/2026, maquettes 94 et 95 validées avec changements) — Personnes par groupe ;
  poignée et heures occupées.**
  - People : chaque groupe liste ses membres (jamais moi), replié par sa flèche ; sa case coche
    ou décoche tous ses membres (`hidden`), un tiret quand une partie seulement l'est. Un groupe
    est montré dès qu'un de ses membres est coché (`groups_on` n'est plus lu). Hors groupe : les
    personnes de `people` qu'aucun groupe listé ne contient.
  - Split view : moi, les personnes hors groupe, puis les groupes, toujours en dernier ; un
    volet de groupe ne montre que ses membres cochés. Vue Team : moi en haut, jamais en double
    dans un groupe (demande de l'utilisateur).
  - Heures : poignée sous la bande des tâches (hauteur gardée comme la largeur d'un panneau,
    `panel_widths["cal-band"]` ; double clic : toutes les tâches), une seule pour tous les
    volets ; défilement des heures commun aux volets, étiquettes une fois. Plus d'échelle de
    temps (60 min). « Fit the whole day » remplacé par Fit the hours in use (demande de
    l'utilisateur) : la plage des cartes affichées, montrée dans le menu, remplit la hauteur.
  - Luminosité du fond (demande du 18/12 à 19:05, maquette 96 à curseurs refusée à 19:14) :
    pas de curseur ; la barre sous la roue chromatique du fond règle aussi sa clarté
    (`Preferences::background_shade`, mis par la roue, retiré par une teinte proposée ; une
    couleur choisie avant garde sa seule teinte). `theme::shade_shift` : 0,6 ne change rien ;
    thème sombre de −0,07 à +0,20 de clarté, thème clair de −0,22 à +0,02 ; tous les paliers
    bougent ensemble, les textes pâles de moitié. Thème sombre éclairci (demandes de 19:35 et
    20:19, choix « layers » parmi quatre essais) : jusqu'à +0,14 au centre ; barres latérales
    × 0,55, cadre × 0,35, cartes, survols et traits un peu plus que le centre (× 1 à 1,35),
    creux et textes inchangés : seuls les fonds bougent, le pourtour reste sombre.
- **D-303 (18/12/2026, option B de D-300, validée par l'utilisateur) — Le Stack d'une
  organisation tenue par son serveur seul.**
  - Constat (rapport de 21:53) : le dossier de l'organisation avait été retiré des ordinateurs
    (D-300, `clear_left`) sans que le serveur tienne l'arbre lisible : les fichiers n'existaient
    plus nulle part en clair (sauvegarde de l'utilisateur). `clear_left` ne part plus
    (`SERVER_KEEPS_STACK` faux) : l'ancien dossier reste, à retirer à la main.
  - Acté : le serveur (Seamline 0.5.6, S-15) tient les dossiers Readable de l'organisation dans
    `<données>/Stack` ; chaque Cleis d'un membre y écrit l'arbre (`stack_org.rs` : index du
    serveur, puis ce qui diffère, puis écritures, reprises et retraits en fond, toutes les 5 s ou
    quand la Library change), en clair dans TLS. Une modification faite sur la machine du
    serveur est prise par un seul Cleis (`take`) et fusionnée comme pour le dossier local
    (`merge_markdown`, `merge_csv`, fichier par une copie temporaire effacée une fois lue).
    Dossiers Encrypted jamais. Rien de l'organisation dans le dossier Stack de l'ordinateur
    (S-13).
  - Un Cleis ne retire du serveur que ce qu'il a lui-même prévu pendant cette session (un autre
    membre peut connaître une page qu'il n'a pas encore reçue) ; une écriture est refusée par le
    serveur tant qu'un changement fait sur sa machine n'a pas été repris.
  - Organisations gardées sur le disque (non volatiles) : inchangé, dossier Stack local.
  - En suspens : un fichier posé à la main dans le dossier du serveur (sans page) n'entre pas
    encore dans la Library ; une page supprimée pendant que tous les Cleis étaient fermés laisse
    son fichier sur le serveur.

- **D-304 (21/12/2026, maquette 97 validée avec changements) — Journaux dans les réglages ;
  Activity en liste virtuelle.**
  - Demande (12:28) : une section Logs en bas de la barre des réglages, qui garde ce qui
    s'affiche en bas de la fenêtre (client) et ce que note le serveur, lisible et facile à
    transmettre. Changements à la validation (12:55) : plus de « for Claude », un seul bouton
    Copy ; Maj+clic choisit une suite de lignes (Ctrl/Cmd+clic une de plus), Copy en haut copie
    la sélection (sinon tout ce qui est montré) ; Ignore retire la marque d'erreur une fois vue.
  - Client : `client_log.rs` (`ClientLog`, fichier `logs.json` du dossier local, 30 jours,
    5 000 lignes au plus) ; un message qui revient est une ligne avec son compte, remontée en
    tête, de nouveau marquée si elle avait été ignorée. Tout message de la barre y entre
    (`log_toast`, sauf Saved / Copied et les confirmations de copie) ; un refus de
    synchronisation y entre avec chaque ligne refusée et sa raison (`refused_why`,
    Seamline 0.5.8), une synchro qui échoue avec son erreur (une fois par raison nouvelle). La
    barre montre « ×N » et Details (ouvre la ligne). Pastille rouge : erreurs non ignorées des
    dernières 24 h.
  - Serveur (Seamline 0.5.8, S-17) : `/v1/logs`, administrateurs seulement ; onglet
    « Server · <organisation> » de la page.
  - Activity (demande de 12:40, lenteurs) : `uniform_list` comme les Contacts
    (`Scrolls::activity`), la recherche ne relit les événements que si quelque chose est tapé.
  - En suspens : les journaux d'une organisation sans serveur (dossier partagé) n'ont pas
    d'onglet Server.
- **D-305 (21/12/2026, maquette 98 validée, « Spaces » retiré de l'invitation) — Espaces non
  réservés à tout le monde ; espaces par sorte.**
  - Constat (13:50) : Stéphane, admin revenu après la purge, ne voyait aucun contact de
    l'organisation. Cause : `give_everyones` sautait les admins (« All » supposé), or les
    espaces sont de bout en bout : un admin n'a la clé d'un espace que s'il en est membre. Deux
    « Uncategorized » étaient nés de là (un admin sans le premier en a fait un second).
  - Acté (demande de 14:06) : tout espace non réservé est à tous les membres, admins compris
    (Vault, Contacts, Stack, Calendar ; pas l'espace des admins, Billing ni ceux d'une autre
    appli) : `screens::org::everyones`, donnés par l'appli d'un admin (`give_everyones`).
    L'invitation n'a plus de choix d'espaces ; un espace réservé se donne après l'adhésion (son
    propriétaire, depuis Spaces › Add member ou People › + Reserved).
  - Spaces par sorte (`SpaceKindUi`, `space_kind`) avec leur New ; espaces réservés des autres
    à part, repliés (`others_reserved`, Join seulement sans propriétaire, D-207).
  - Espaces Stack : `SpaceInfo::library` (ajout, `serde(default)`), sortis de `s.spaces` par
    `take_calendars` vers `Session::stack_spaces`, chacun une section de la Stack.
  - En suspens : le second « Uncategorized » vide reste à supprimer à la main ; un membre retiré
    d'un espace non réservé y est remis à la synchro suivante d'un admin (voulu).


- **D-306 (21/12/2026, demande « impératif ») — Jamais un contact fait deux fois entre Cleis et
  une boîte (Microsoft, Google) ; jamais un enregistrement renvoyé en boucle.**
  - Constat (16:38) : contacts de l'organisation en double et en triple dans Cleis et dans
    Outlook, deux « Uncategorized » ; (16:51) le journal d'activité rempli de « Edited · — ·
    Uncategorized » par chaque ordinateur, chaque seconde ; (17:00) « 1 change not taken by the
    server (label colours) » ×84.
  - Causes : deux dossiers de Cleis liés au même dossier distant se nourrissaient l'un l'autre ;
    des liens perdus (erreur au milieu d'une synchro : tout le travail fait jeté) refaisaient
    chaque contact des deux côtés ; la fiche des couleurs d'étiquettes (`clabel`), mise à part à
    chaque synchro parce que sa copie diffère par son chiffrement seul, était fusionnée puis
    réécrite et renvoyée par chaque ordinateur, sans fin (refusée par le serveur quand une autre
    était passée avant).
  - Décidé : `mailbox::plan` rapproche par identité (`identity` : nom + e-mail, sinon nom +
    téléphone, sinon nom + société) un contact non lié d'un contact distant non lié ; une copie
    d'une identité déjà liée n'est ni créée ni ajoutée ; 200 créations au plus par tour
    (`MAX_MADE_PER_SYNC`) ; une synchro qui effacerait plus de la moitié des liens (et plus de
    10) est refusée (`erases_too_many`). Un dossier distant n'est lié qu'à un dossier de Cleis
    (`mailbox_link_from`, `run` saute le second, avec un message) ; le travail fait avant une
    erreur est gardé, l'erreur notée dans Settings › Logs ; rien ne se synchronise tant que les
    contacts sont verrouillés. Couleurs d'étiquettes : réécrites seulement si la fusion change
    quelque chose (`SharedLabels::to_write`), égalité de date départagée par la couleur (mêmes
    fiches partout, dans n'importe quel ordre). Coupe-circuit général (`org::hold_runaways`) :
    un enregistrement envoyé plus de 20 fois en 5 minutes ne part plus qu'une fois toutes les
    30 s (rien de perdu, noté dans les journaux).
  - En suspens : les doubles déjà faits se nettoient par Merge & fix (en écriture, un double lié
    mis à la corbeille efface sa copie dans la boîte) ; le second « Uncategorized » à supprimer
    à la main ; tant qu'un ordinateur garde une version d'avant, la boucle des couleurs peut
    reprendre entre deux d'entre eux ; limite de débit côté serveur (Seamline) non faite.

- **D-307 (21/12/2026) — Les calendriers de compte fusionnés réglage par réglage entre
  ordinateurs.**
  - Constat (16:58) : la case Tasks d'un compte se redécoche après un redémarrage ou une mise à
    jour, malgré le correctif du 17/12 (heure de lecture et erreur sorties de la date).
  - Cause : `calendar.outside` était un seul réglage, daté en bloc ; le dernier ordinateur qui
    touchait n'importe quoi d'un calendrier (nom relu, couleur, montré) rendait toute sa liste,
    sa vieille valeur de Tasks comprise.
  - Décidé : chaque réglage de chaque calendrier a sa date (`calendar.outside/<clé>/<champ>`,
    `Preferences::stamp_from`) ; la fusion (`merged_outside`) prend chaque réglage du côté qui
    l'a changé en dernier, l'heure de lecture et l'erreur de cet ordinateur ; un calendrier
    retiré d'un côté (`…/<clé>/-`) part s'il n'a pas changé depuis de l'autre. Une copie datée
    à l'ancienne garde la date de la liste pour ce qui n'a pas changé. Essai
    `account_calendars_merge_setting_by_setting`.
  - En suspens : un ordinateur resté sur une version d'avant peut encore rendre sa liste
    entière ; la case est à recocher une fois après la mise à jour.
  - Suite (17:00, « sur Google ET Microsoft ») : tout événement que Cleis fait dans un compte
    porte un `transactionId` (`outlook::event_tx`, les copies de tâches avaient déjà le leur) ;
    chez Google, il donne l'id de l'événement (`ics::google_id`, base32hex) : Google le fait
    une fois (409 « duplicate » ensuite, l'appli le change alors, et le rétablit s'il était
    supprimé). Avant d'écrire, Microsoft et Google sont relus (`no_task_twice`, Google compris) :
    une copie déjà là est changée, jamais refaite (événements qui ne se répètent pas ; les
    doubles retirés : copies de tâches seulement, une série ayant plusieurs occurrences). Un
    événement fait par Cleis depuis un des miens n'est jamais relu comme un second. Contacts :
    Microsoft et Google passent par `mailbox::plan` (identité, plafonds).


- **D-308 (22/12/2026) — Couleurs d'étiquettes gardées ; plus de déplacement vers le
  serveur ; pas de Stack dans Spaces.**
  - Couleurs : la fiche `clabel` d'une organisation vit dans un de ses dossiers de contacts
    (« Uncategorized » d'abord) ; supprimer ce dossier l'emportait (couleurs perdues chez
    tous). Désormais `contact_labels::shared_space` prend le dossier qui la tient déjà ;
    `keep_colours_of` la recopie dans un autre dossier avant toute suppression d'espace ;
    une organisation sans couleurs reprend celles de chaque membre (`share_mine_if_none`,
    fusion par date). En suspens : une fiche propre à l'organisation côté serveur (Seamline),
    hors de tout dossier.
  - Déplacement des données d'une organisation hors du fichier du coffre (0.5.3, maquette
    91) retiré : des collègues restaient bloqués (« Moving local data to server »). Une
    organisation déjà dans le fichier y reste ; seule une organisation rejointe sans rien sur
    le disque est gardée en mémoire.
  - Settings › Spaces sans partie Stack (on n'y crée pas d'espace de Stack) ; les dossiers
    du Stack se règlent dans Settings › l'organisation › Stack.
  - Dates de changement : jamais avant la copie remplacée (`MAX(now, changed + 1)`), contre
    l'horloge d'un ordinateur en retard. Dossiers de contacts Outlook : sous-dossiers lus
    (trois niveaux).

- **D-309 (22/12/2026) — Une boîte reconnectée reçoit un identifiant neuf.**
  - Constat : fiche `mbox` refusée à chaque synchro (« erased on the server »), connexion au
    compte de l'organisation perdue à chaque redémarrage.
  - Cause : Disconnect efface la fiche `mailbox-<espace>` ; la reconnexion la recréait sous
    le même identifiant, qu'un serveur ne reprend jamais une fois effacé. Elle ne vivait donc
    qu'en mémoire.
  - Décidé : `mailbox::new_mailbox_id` à chaque connexion ; `forget_shown` efface les fiches
    d'avant ; `of_shown` prend la plus récente ; une fiche refusée parce qu'effacée est
    retirée ici. Essai : fin de `work_account_and_shared_mailbox` (échoue avec l'ancien id).
  - En suspens : le même refus vise tout enregistrement effacé puis remis sous son
    identifiant (Ctrl+Z d'un événement ou d'une tâche de l'organisation dont l'effacement est
    déjà parti, réponse à un événement retirée puis redonnée). À corriger dans Seamline :
    accepter une ligne changée après son effacement.

- **D-310 (22/12/2026) — Ce qui appartient à l'organisation est tenu par son serveur**
  (demande : « tout ce qui peut être détenu par Seamline lié au serveur doit l'être » ;
  Seamline S-18, 0.5.10).
  - Couleurs des étiquettes et des métiers : dans l'espace commun de l'organisation (celui de
    son calendrier), que ni l'appli ni le serveur ne laissent supprimer
    (`contact_labels::common_space`, `gather` : ce qu'une version d'avant écrit encore dans un
    dossier de contacts y est repris, le choix le plus récent gardé). L'espace est créé par un
    admin à la première couleur s'il n'existe pas.
  - Espaces uniques (calendrier, « Uncategorized », admins) : le serveur dit lequel
    (`State.only`, `org::only_space`) ; créé en même temps ailleurs, le second est refusé et ce
    qu'il tenait passe au premier (`Vault::fold_space`, `OrgSession::refused_only`). Une
    organisation d'avant : `claim_spaces` (admin, une fois par session) nomme le plus rempli.
    Billing n'en est pas : réservé à ses membres, il peut y en avoir deux voulus.
  - Colonnes du Vault employées par des éléments de l'organisation : dans la fiche de chaque
    espace qui les emploie (`SharedLabels::columns`, `columns::follow_shared` /
    `share_changes`) ; avant, les autres membres recevaient la valeur sans la colonne. Elles
    arrivent masquées ; nom, sorte et portée suivent le dernier changement ; ordre, largeur et
    affichage restent à chacun. Par espace et non en commun : le nom d'une colonne d'un espace
    réservé ne sort pas de lui.
  - Élément effacé puis remis (Ctrl+Z) : dit au serveur (`Changes::again`, table `again` du
    coffre), qui le reprend.
  - Trouvé au passage : l'espace des admins était « le premier espace caché », donc parfois un
    espace de Reelin ; `org::admin_space` ne prend que le bon.
  - Restent à chacun, voulu : tri, colonnes affichées, favoris, problèmes de Health ignorés,
    faux doublons, préférences d'interface.
  - Dossier partagé (sans serveur) : pas d'espace unique ni de `claim_spaces`.
  - En suspens : serveur d'avant 0.5.10 : tout marche, sans les espaces uniques ni la reprise
    d'un élément effacé.

- **D-311 (22/12/2026) — Stack : ce qu'un callout tient, pages HTML sous l'interface, médias
  glissés, vignettes et taille du lecteur** (demandes de 10:27, 10:33, 10:38, 10:43).
  - Callout et citation tiennent tout bloc (`BlockKind::frames`, `Block::children`, dessinés
    par `page_blocks::held`) : « / », un raccourci Markdown, un collage y mettent le bloc (« / »
    transformait le callout lui-même) ; Turn into change toujours le bloc. Entrée reste dans le
    callout, une dernière ligne vide en sort. Devenu un texte, il rend ce qu'il tenait après
    lui. Un callout sans texte à lui ne montre pas sa ligne vide. Markdown : `> ` devant chaque
    ligne, relu ; import Notion : le contenu d'un callout reste dedans.
  - Glisser : `Side::{Above, Below, In}` (`landing`), pour un bloc, un fichier de l'ordinateur
    ou une page. Dans un bloc de code, le texte des blocs rejoint ses lignes (le code ne tient
    que du texte) ; un bloc sans texte se pose à côté. Un fichier dans un callout, une bascule ou une
    colonne ne part plus à la corbeille (`files_follow` ne lisait que le premier niveau).
  - Pages HTML : une vue web du système est toujours au-dessus de la fenêtre. La liste des menus
    à la main (`menu_open`) en oubliait (clic droit, « / », dialogues). Désormais tout ce qui
    flotte porte `ui::cover()` et note sa place au dessin ; `code_view::follow_webs`, dernier
    dessiné, découpe la vue web à ces places (Windows : région ; Mac : cachée). Pas de liste.
  - Clavier : une vue web cliquée (ou créée) garde le clavier ; `focus_parent` au clic dans
    Cleis et avant de la retirer, `with_focused(false)` à la création.
  - Médias : `PageDrag::tile` (vignette d'un dossier) et `BlockDrag` sur le fichier lui-même
    (plus seulement sa poignée) ; dans un dossier média, le fichier quitte la page ; sorti,
    il est à la page ; un Ctrl+Z.
  - Vignettes : `lib_files::tile_picture` ; HTML dessiné par la vue web du système, hors de vue
    (`cleis_webview::Shot`), les autres par `lib_glance` (tuiles, bande du lecteur).
  - Lecteur : 85 % de la zone, au ratio de l'image, du film ou de la page d'un PDF, sinon de
    la zone (`pop_size`) ; une taille donnée à la main vaut pour ce fichier seulement
    (`viewer_size` retiré des préférences). Une petite image reste nette (100 % au plus).
  - Colonnes Trades et Labels des Contacts : larges comme la fiche la plus chargée de la liste
    (`tags_width`), jamais coupées ; une largeur plus grande donnée à la main est gardée.
  - Windows : toutes les vues web partagent un navigateur, qui refuse des réglages différents
    (0x8007139F) : `Shot` prend ceux de `Page` et coupe son son. Vérifié sur un vrai PC
    (`examples/check.rs`) ; sur Mac, compilé seulement.
  - Bord des volets : peint en dernier, il prenait les clics du lecteur, plus large désormais
    (`ui::edges_off` tant que le lecteur est ouvert).
  - En suspens : sur Mac, une page HTML se cache entière sous un menu (pas de région).
- **D-312 Audit avant 0.5.8** (22/12/2026, demande de l'utilisateur : « lance l'audit »). Constats
  et corrections : `docs/AUDIT-2026-12-22.md` ; serveur : S-19.
  - Place personnelle : la copie lue reste telle quelle, la fusion se fait dans un fichier
    temporaire (`sync::outgoing`) ; versions gardées par une 0.5.7 oubliées une fois
    (`SyncConfig::read_again`). Liste des morceaux : `cleis_store::Listed` (colonne `changed` de
    `files_apart`), 32 Mio lus par tour (`SyncReport::more` : un tour de plus aussitôt).
  - Sauvegarde du jour écrite hors de l'interface (`Vault::copier`).
  - Rechiffrement : `/v1/spaces/rekey-rows` par parties (Seamline 0.5.10, sinon un message) ;
    changements non envoyés remis sous la nouvelle clé.
  - Dossier partagé : `Engine::read_from` relit depuis le début quand l'ordre des opérations
    déjà lues a changé.
  - Comptes : `ics::graph_change` / `google_change` n'envoient que les champs changés, l'événement
    relu juste avant.
  - Les sept points soumis à l'utilisateur sont tranchés : D-313.
- **D-313 Suites de l'audit** (22/12/2026, réponses de l'utilisateur ; maquette 99 validée).
  1. **Fermer Cleis envoie ce qui attend, ou demande** (`screens/leaving.rs`, maquette 99, option
     B : la liste). Pour une organisation tenue par son serveur seulement (S-13). Quitter (icône,
     menu, mise à jour, déplacement du coffre) et le cadenas qui verrouille tout passent par
     `CleisApp::leave`. Inactivité : le coffre reste en mémoire, verrouillé, le temps d'envoyer
     (`Held`) ; ordinateur qui s'éteint : un dernier envoi de trois secondes (`last_send`).
  2. **Événements répétés écrits en séries** dans Outlook et Google (`ics::graph_series`,
     `google_series`), à l'heure locale. Leurs occurrences ne sont jamais relues comme des
     événements (`Instance::series`). Un titre changé n'envoie ni heures ni règle : Outlook
     remettrait à zéro les occurrences modifiées. Tant qu'un ordinateur du coffre a une version
     avant 0.5.8 (vu depuis moins de 60 jours), une copie unique comme avant (`series_on`) : cette
     version prendrait les occurrences pour des doubles et effacerait l'événement. Un événement
     fait dans l'agenda d'un compte et répété est remplacé par ses occurrences. Les 29, 30 et 31
     tombent le dernier jour des mois courts, comme dans Cleis. Les tâches répétées restent en
     copie unique.
  3. Signature des versions du serveur : laissé tel quel.
  4. **Restaurer une sauvegarde personnelle** ramène le coffre à son état d'alors, après une
     sauvegarde de l'état actuel (sans elle, rien n'est changé) : `Vault::restore_from`, daté de
     maintenant pour que les places et les autres ordinateurs suivent. Restent : espaces
     d'organisation, réglages, appareils, ce qui appartient aux comptes. Une page revient par un
     changement de plus (`PageDoc::back_to`), jamais remplacée. L'effacement d'un espace se compare
     maintenant par date dans `merge_from`.
  5. Invitations d'un administrateur retiré annulées : Seamline S-20.
  6. **Un enregistrement illisible est mis de côté**, noté une fois dans Logs
     (`Vault::new_unread`), et reste dans le fichier. Ce qui suit une liste (boîte de contacts,
     dossier Stack, copies de tâches) s'arrête alors : jamais pris pour un effacement
     (`has_unread`).
  7. **Sauvegardes de l'organisation sans limite de taille** (S-20) : la limite de 256 Mo venait
     du fichier tenu entier en mémoire des deux côtés. Format 2 scellé par morceaux de 4 Mio
     (`org_file.rs`), les sauvegardes d'avant s'ouvrent toujours ; déplacement et téléchargement
     écrits au fil de l'eau.
- **D-314 Un coffre déjà là, dans un dossier synchronisé** (26/12/2026, maquette 100 validée ;
  version 0.5.9). Constat de l'utilisateur : son dossier Synology est présent sur chaque
  ordinateur, et Cleis ne proposait que d'en créer un nouveau (« Un coffre est déjà là »), le bon
  bouton (« Restore my vault ») étant en bas, sans emphase.
  - Premier écran : « I already have a vault » en premier (`Start::Have`, dossier, NAS, SFTP),
    seul une fois choisi ; « Local account » s'appelle « New vault » ; plus de carte à part.
    `find_vaults` : le dossier, sinon son sous-dossier `Cleis` ; les doubles « conflict » en
    dernier.
  - Jamais deux programmes sur un coffre ouvert : dans un dossier synchronisé (`synced_by` :
    marques laissées par les programmes, noms habituels, partage réseau ; sinon la case
    « Synchronized folder » ou la question dans Settings), Cleis travaille dans sa copie locale
    et tient à jour celle du dossier (`SyncConfig::keep_in_step`). Une clé de récupération est
    alors toujours faite, même sans mot de passe.
  - « Keep a copy here » pour un coffre déjà dans un tel dossier : fait au démarrage suivant
    (`folders::keep_here`, `Location::keep_here`), tout copié et comparé avant que rien ne soit
    retiré, repris proprement après une coupure (`keep-here.partial`). Le fichier garde sa place
    et son nom : les ordinateurs déjà liés n'ont rien à changer. Rien d'automatique.
  - Un coffre que l'ordinateur d'à côté a ouvert (`in_use_elsewhere` : ses fichiers
    `.sync.json`, `.device`, `.unlock` à côté) n'est pas repris d'ici, ni par le premier écran ni
    par « Add a place » : on dit quoi faire là-bas.
  - Défaut trouvé en route : Move… (D-211) laissait le dossier Stack (contenus des fichiers,
    D-296) et le cherchait à côté du nouvel emplacement ; `stack_stays` le note dans
    `location.json`. Un coffre déplacé avec 0.5.4 à 0.5.8 : redonner son ancien dossier Stack
    (`location.json`, `stack`), rien n'est perdu.
