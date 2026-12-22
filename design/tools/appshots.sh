#!/bin/bash
# Captures the real app (demo data) under a virtual X display, dark theme (user's choice,
# 25/11/2026; pass THEMES="dark light" for both).
# Needs: Xvfb, ImageMagick `import`, mesa-vulkan-drivers (llvmpipe). Output: target/app-captures/.
# ONLY="vault-dark members-dark" takes only those. UI_LANG=fr: French interface, into
# target/app-captures/fr/. SIZE=1100x700: a small screen and window, into
# target/app-captures/1100x700/. A capture waits until the window is drawn
# (not a fixed time); an app that stops or never draws fails the run (audit X-5).
set -e
root=$(cd "$(dirname "$0")/../.." && pwd)
cargo build -q -p cleis-app --manifest-path "$root/Cargo.toml"
out="$root/target/app-captures${UI_LANG:+/$UI_LANG}${SIZE:+/$SIZE}"; mkdir -p "$out"
lang="${UI_LANG:+--lang $UI_LANG} ${SIZE:+--size $SIZE}"
failed=()
shot() { # name, args...
  local name=$1; shift
  if [ -n "$ONLY" ] && [[ " $ONLY " != *" $name "* ]]; then return; fi
  if ! xvfb-run -a -s "-screen 0 ${SIZE:-1440x900}x24" bash -c "
      '$root/target/debug/cleis' $* $lang >/dev/null 2>&1 & pid=\$!
      drawn=0
      for i in \$(seq 1 60); do
        sleep 0.5
        kill -0 \$pid 2>/dev/null || exit 3
        import -window root /tmp/appshot-probe.png 2>/dev/null || continue
        sd=\$(convert /tmp/appshot-probe.png -format '%[fx:standard_deviation>0.02]' info: 2>/dev/null)
        if [ \"\$sd\" = 1 ]; then drawn=\$((drawn+1)); else drawn=0; fi
        [ \$drawn -ge 3 ] && break
      done
      [ \$drawn -ge 3 ] || { kill \$pid; exit 4; }
      sleep 1.5
      import -window root '$out/$name.png'
      kill \$pid"; then
    failed+=("$name")
  fi
}
for theme in ${THEMES:-dark}; do
  shot "unlock-$theme" --demo --theme $theme
  shot "unlock-hello-$theme" --demo --unlock-with hello --theme $theme
  # 27/11/2026 (mockups 37, 38): the new screens.
  shot "unlock-pin-$theme" --demo --unlock-with pin --theme $theme
  shot "folder-new-$theme" --demo --unlocked --menu new-folder --theme $theme
  shot "folder-rename-$theme" --demo --unlocked --menu rename-folder --theme $theme
  shot "pin-setup-$theme" --demo --unlocked --tab settings --page security --menu pin-setup --theme $theme
  shot "erase-account-$theme" --demo --unlocked --tab settings --page account --menu erase-account --theme $theme
  shot "github-$theme" --demo --unlocked --tab settings --page account --menu github --theme $theme
  shot "github-create-$theme" --demo --unlocked --tab settings --page account --menu github-create --theme $theme
  shot "github-install-$theme" --demo --unlocked --tab settings --page account --menu github-install --theme $theme
  shot "account-menu-$theme" --demo --unlocked --menu account --theme $theme
  shot "profile-menu-$theme" --demo --unlocked --menu profile-menu --theme $theme
  shot "trash-menu-$theme" --demo --unlocked --menu ctx-trash --theme $theme
  shot "recovery-keys-$theme" --demo --unlocked --menu recovery --theme $theme
  shot "profile-edit-$theme" --demo --unlocked --menu profile-edit --theme $theme
  shot "website-column-$theme" --demo --unlocked --menu website --theme $theme
  shot "space-members-$theme" --demo --unlocked --tab settings --page spaces --menu space-members --theme $theme
  shot "account-page-$theme" --demo --unlocked --tab settings --page account --theme $theme
  shot "accounts-$theme" --demo --unlocked --tab settings --page accounts --theme $theme
  shot "accounts-contacts-$theme" --demo --unlocked --tab settings --page accounts --menu acc-contacts --theme $theme
  shot "use-for-$theme" --demo --unlocked --tab calendar --menu use-for --theme $theme
  # 28/11/2026 (mockups 49): filters, preferences, places, backups, chosen folders, leaving.
  shot "filter-show-$theme" --demo --unlocked --menu filter-show --theme $theme
  shot "all-items-lines-$theme" --demo --unlocked --theme $theme
  shot "preferences-$theme" --demo --unlocked --tab settings --page preferences --theme $theme
  shot "sync-places-$theme" --demo --unlocked --tab settings --page sync --menu sync-places --theme $theme
  shot "sync-add-place-$theme" --demo --unlocked --tab settings --page sync --menu add-place --theme $theme
  shot "org-contacts-$theme" --demo --unlocked --tab settings --page org-contacts --menu mailbox --theme $theme
  shot "org-contacts-none-$theme" --demo --unlocked --tab settings --page org-contacts --menu mailbox-connect --theme $theme
  # Mockups 88a-88d (D-297): the organization's Stack, the mailbox's uses, Send.
  shot "org-stack-$theme" --demo --unlocked --tab settings --page org-stack --theme $theme
  shot "my-stack-$theme" --demo --unlocked --tab settings --page files --theme $theme
  shot "mailbox-ask-$theme" --demo --unlocked --tab settings --page org-contacts --menu mailbox-ask --theme $theme
  shot "mailbox-ask-shared-$theme" --demo --unlocked --tab settings --page org-contacts --menu mailbox-ask-shared --theme $theme
  shot "invite-send-$theme" --demo --unlocked --tab settings --page members --menu invite-send --theme $theme
  # Mockups 73e, 73f: the shared mailbox's calendars (Settings › Calendar, Team view).
  shot "org-calendar-mailbox-$theme" --demo --unlocked --tab settings --page org-calendar --menu mailbox-shared --theme $theme
  shot "team-mailbox-$theme" --demo --unlocked --tab calendar --cal team --menu mailbox-shared --theme $theme
  # Lot 70: the Calendar's project time (D-251: Billing itself left Cleis for Reelin).
  for b in cal-detail; do
    shot "bill-$b-$theme" --demo --unlocked --tab billing --bill $b --theme $theme
  done
  shot "shared-new-$theme" --demo --unlocked --tab settings --page sync --menu shared-new --theme $theme
  shot "shared-form-$theme" --demo --unlocked --tab settings --page sync --menu shared-form --theme $theme
  shot "sync-place-kept-$theme" --demo --unlocked --tab settings --page sync --menu place-kept --theme $theme
  # 07/12/2026 (D-207, D-208): a reserved space's owner; a place's data erased.
  shot "cal-team-tasks-$theme" --demo --unlocked --tab calendar --cal team-tasks --theme $theme
  shot "space-members-reserved-$theme" --demo --unlocked --tab settings --page spaces --menu space-members-reserved --theme $theme
  shot "sync-erase-place-$theme" --demo --unlocked --tab settings --page sync --menu erase-place --theme $theme
  # 01/12/2026 (D-174, D-176): a NAS place, the vault's devices, the Navigation page.
  shot "place-nas-$theme" --demo --unlocked --tab settings --page sync --menu place-nas --theme $theme
  shot "devices-$theme" --demo --unlocked --tab settings --page devices --theme $theme
  shot "navigation-$theme" --demo --unlocked --tab settings --page navigation --theme $theme
  shot "sync-other-vault-$theme" --demo --unlocked --tab settings --page sync --menu other-vault --theme $theme
  shot "sync-backups-$theme" --demo --unlocked --tab settings --page sync --menu backups --theme $theme
  shot "onedrive-folders-$theme" --demo --unlocked --tab settings --page sync --menu onedrive-folders --theme $theme
  shot "leave-refused-$theme" --demo --unlocked --tab settings --page server --menu leave-refused --theme $theme
  # 28/11/2026 (mockups 50): sign-in labels, finding a password in Health, the organization's backups.
  shot "sign-in-menu-$theme" --demo --unlocked --menu sign-in --theme $theme
  shot "sign-in-new-$theme" --demo --unlocked --menu sign-new --theme $theme
  shot "sign-in-edit-$theme" --demo --unlocked --menu sign-edit --theme $theme
  shot "health-find-$theme" --demo --unlocked --menu health-find --theme $theme
  shot "health-find-none-$theme" --demo --unlocked --menu health-none --theme $theme
  shot "cal-plus-$theme" --demo --unlocked --tab calendar --menu cal-plus --theme $theme
  shot "cal-plus-open-$theme" --demo --unlocked --tab calendar --menu cal-plus-open --theme $theme
  shot "health-ignored-$theme" --demo --unlocked --menu health-ignored --theme $theme
  shot "health-ignore-menu-$theme" --demo --unlocked --menu health-ignore-menu --theme $theme
  shot "ax-attention-$theme" --demo --unlocked --menu ax-attention --theme $theme
  shot "org-sync-$theme" --demo --unlocked --tab settings --page org-backups --menu org-backup-list --theme $theme
  # 28/11/2026 (mockups 52, 53): the inspector's essentials, Add a field, license keys, several
  # subscriptions, items of the same name grouped, the grouping preference.
  shot "inspector-min-$theme" --demo --unlocked --menu inspector-min --theme $theme
  shot "add-field-$theme" --demo --unlocked --menu add-field --theme $theme
  shot "folder-pick-$theme" --demo --unlocked --menu folder-pick --theme $theme
  shot "folder-make-$theme" --demo --unlocked --menu folder-make --theme $theme
  shot "license-keys-$theme" --demo --unlocked --menu license-keys --theme $theme
  shot "plans-$theme" --demo --unlocked --menu plans --theme $theme
  shot "plan-rename-$theme" --demo --unlocked --menu plan-rename --theme $theme
  shot "groups-$theme" --demo --unlocked --menu groups --theme $theme
  shot "groups-open-$theme" --demo --unlocked --menu groups-open --theme $theme
  shot "prefs-groups-$theme" --demo --unlocked --tab settings --page preferences --theme $theme
  # 27/11/2026 (D-104): Microsoft and Google sync.
  shot "account-pick-microsoft-$theme" --demo --unlocked --tab settings --page account --menu pick-microsoft --theme $theme
  shot "cloud-microsoft-$theme" --demo --unlocked --tab settings --page account --menu cloud-microsoft --theme $theme
  shot "welcome-cloud-google-$theme" --demo --welcome-signin --menu cloud-google --theme $theme
  shot "cloud-google-$theme" --demo --unlocked --tab settings --page account --menu cloud-google --theme $theme
  shot "account-onedrive-$theme" --demo --unlocked --tab settings --page account --menu onedrive --theme $theme
  shot "account-gdrive-$theme" --demo --unlocked --tab settings --page account --menu gdrive --theme $theme
  shot "welcome-signin-$theme" --vault "/tmp/cleis-none-$RANDOM/vault.cleis" --welcome-signin --theme $theme
  shot "profile-edit-$theme" --demo --unlocked --menu profile-edit --theme $theme
  # 28/11/2026 (0.2.4, mockups 48): folder lines, search clear, type menu, birthday calendar,
  # folder icons, billing period, folder lines in Preferences, the window narrower than its columns.
  shot "vault-lines-$theme" --demo --unlocked --theme $theme
  shot "search-clear-$theme" --demo --unlocked --menu search-text --theme $theme
  shot "contacts-lines-$theme" --demo --unlocked --tab contacts --theme $theme
  shot "contact-kind-menu-$theme" --demo --unlocked --menu kind-menu --theme $theme
  shot "contact-birthday-$theme" --demo --unlocked --menu birthday-cal --theme $theme
  shot "folder-icon-$theme" --demo --unlocked --menu ctx-space-icon --theme $theme
  shot "price-period-$theme" --demo --unlocked --menu price-period --theme $theme
  shot "prefs-lines-$theme" --demo --unlocked --tab settings --page preferences --theme $theme
  shot "welcome-local-$theme" --vault "/tmp/cleis-none-$RANDOM/vault.cleis" --welcome-local --theme $theme
  shot "org-pin-setup-$theme" --demo --unlocked --tab settings --page policy --menu org-pin-setup --theme $theme
  # 27/11/2026 (mockups 42, D-98): organization access, logo, deleting the server.
  shot "policy-access-$theme" --demo --unlocked --tab settings --page policy --menu policy-access --theme $theme
  shot "org-password-$theme" --demo --unlocked --menu org-password --theme $theme
  shot "server-logo-$theme" --demo --unlocked --tab settings --page server --theme $theme
  shot "delete-org-$theme" --demo --unlocked --tab settings --page server --menu delete-org --theme $theme
  # 27/11/2026 (mockups 43a, 44a, 45a): Change asks first, Contacts as the Vault, shortcuts' grid.
  shot "health-change-$theme" --demo --unlocked --menu health-change --theme $theme
  shot "contacts-org-$theme" --demo --unlocked --menu contacts-org --theme $theme
  shot "ctx-password-$theme" --demo --unlocked --menu ctx-password --theme $theme
  shot "shortcuts-$theme" --demo --unlocked --tab settings --page shortcuts --theme $theme
  shot "account-$theme" --demo --unlocked --tab settings --page account --theme $theme
  shot "vault-open-padlock-$theme" --demo --unlocked --unlock-with nothing --theme $theme
  shot "vault-$theme" --demo --unlocked --theme $theme
  shot "update-$theme" --demo --unlocked --update 0.2.1 --theme $theme
  shot "update-confirm-$theme" --demo --unlocked --update 0.2.1 --menu update --theme $theme
  shot "updates-settings-$theme" --demo --unlocked --update 0.2.1 --tab settings --theme $theme
  shot "filter-$theme" --demo --unlocked --menu filter --theme $theme
  shot "columns-$theme" --demo --unlocked --menu new-column --theme $theme
  shot "import-$theme" --demo --unlocked --tab settings --page import --import "$root/design/tools/notion-export.csv" --theme $theme
  shot "import-review-$theme" --demo --unlocked --tab settings --page import --import "$root/design/tools/notion-export.csv" --review --theme $theme
  shot "contacts-$theme" --demo --unlocked --tab contacts --theme $theme
  shot "contact-photo-$theme" --demo --unlocked --tab contacts --menu contact-photo --theme $theme
  shot "merge-$theme" --demo --unlocked --tab contacts --page merge --theme $theme
  shot "health-$theme" --demo --unlocked --tab health --theme $theme
  shot "health-where-$theme" --demo --unlocked --tab health --menu health-where --theme $theme
  shot "health-open-$theme" --demo --unlocked --tab health --menu health-open --theme $theme
  shot "health-leak-$theme" --demo --unlocked --tab health --menu health-leak --theme $theme
  shot "account-$theme" --demo --unlocked --tab settings --page account --theme $theme
  shot "settings-default-$theme" --demo --unlocked --tab settings --theme $theme
  shot "wheel-$theme" --demo --unlocked --tab settings --menu wheel --theme $theme
  shot "security-$theme" --demo --unlocked --tab settings --page security --theme $theme
  shot "parts-$theme" --demo --unlocked --tab settings --page security --menu parts --theme $theme
  shot "parts-locked-$theme" --demo --unlocked --menu parts-locked --theme $theme
  shot "recovery-key-$theme" --demo --unlocked --tab settings --page security --menu recovery-key --theme $theme
  shot "open-code-$theme" --demo --unlocked --tab settings --page security --menu open-code --theme $theme
  shot "autofill-$theme" --demo --unlocked --tab settings --page autofill --theme $theme
  shot "quick-access-$theme" --demo --unlocked --quick-access --theme $theme
  shot "sync-$theme" --demo --unlocked --tab settings --page sync --theme $theme
  shot "restore-$theme" --vault "/tmp/cleis-none-$RANDOM/vault.cleis" --restore --theme $theme
  shot "welcome-$theme" --vault "/tmp/cleis-none-$RANDOM/vault.cleis" --theme $theme
  shot "welcome-org-$theme" --vault "/tmp/cleis-none-$RANDOM/vault.cleis" --org-welcome --theme $theme
  shot "org-pin-$theme" --demo --unlocked --menu org-pin --theme $theme
  shot "policy-pin-$theme" --demo --unlocked --tab settings --page policy --menu policy-pin --theme $theme
  shot "create-org-$theme" --demo --unlocked --no-org --tab settings --page join --theme $theme
  shot "create-folder-$theme" --demo --unlocked --no-org --tab settings --page join --menu create-folder --theme $theme
  shot "create-server-$theme" --demo --unlocked --no-org --tab settings --page join --menu create-server --theme $theme
  shot "data-place-$theme" --demo --unlocked --no-org --tab settings --page join --menu data-place --theme $theme
  shot "create-server-here-$theme" --demo --unlocked --no-org --tab settings --page join --menu create-server-here --theme $theme
  shot "members-$theme" --demo --unlocked --tab settings --page members --theme $theme
  shot "members-per-member-$theme" --demo --unlocked --tab settings --page members --menu code-per-member --theme $theme
  shot "invite-$theme" --demo --unlocked --tab settings --page members --menu invite --theme $theme
  shot "invite-code-$theme" --demo --unlocked --tab settings --page members --menu invite-code --theme $theme
  shot "new-role-$theme" --demo --unlocked --tab settings --page members --menu new-role --theme $theme
  shot "policy-$theme" --demo --unlocked --tab settings --page policy --theme $theme
  shot "encryption-$theme" --demo --unlocked --tab settings --page encryption --theme $theme
  shot "rekey-$theme" --demo --unlocked --tab settings --page encryption --menu rekey --theme $theme
  shot "server-$theme" --demo --unlocked --tab settings --page server --theme $theme
  shot "addresses-$theme" --demo --unlocked --tab settings --page server --menu addresses-menu --theme $theme
  shot "addresses-down-$theme" --demo --unlocked --tab settings --page server --menu addresses-down --theme $theme
  shot "org-calendar-$theme" --demo --unlocked --tab settings --page org-calendar --menu org-subscribe --theme $theme
  shot "join-$theme" --demo --no-org --unlocked --tab settings --page join --theme $theme
  shot "create-elsewhere-$theme" --demo --no-org --unlocked --tab settings --page join --menu create-elsewhere --theme $theme
  shot "server-here-$theme" --demo --unlocked --tab settings --page server-here --theme $theme
  shot "org-backups-$theme" --demo --unlocked --tab settings --page org-backups --theme $theme
  shot "activity-$theme" --demo --unlocked --tab activity --theme $theme
  shot "new-space-$theme" --demo --unlocked --menu new-space --theme $theme
  shot "server-code-$theme" --demo --unlocked --menu server-code --theme $theme
  shot "super-admin-$theme" --demo --unlocked --tab settings --page members --menu super-admin --theme $theme
  shot "profile-$theme" --demo --unlocked --tab settings --page preferences --theme $theme
  shot "devices-$theme" --demo --unlocked --tab settings --page devices --theme $theme
  shot "spaces-$theme" --demo --unlocked --tab settings --page spaces --theme $theme
  shot "rename-space-$theme" --demo --unlocked --tab settings --page spaces --menu rename-space --theme $theme
  shot "new-folder-$theme" --demo --unlocked --menu new-folder --theme $theme
  shot "folder-menu-$theme" --demo --unlocked --menu folder-menu --theme $theme
  shot "delete-folder-$theme" --demo --unlocked --menu delete-folder --theme $theme
  shot "delete-space-$theme" --demo --unlocked --tab settings --page spaces --menu delete-space --theme $theme
  shot "ctx-entry-$theme" --demo --unlocked --menu ctx-entry --theme $theme
  shot "ctx-space-$theme" --demo --unlocked --menu ctx-space --theme $theme
  shot "ctx-contact-$theme" --demo --unlocked --tab contacts --menu ctx-contact --theme $theme
  shot "ctx-list-$theme" --demo --unlocked --menu ctx-list --theme $theme
  shot "ctx-sidebar-$theme" --demo --unlocked --menu ctx-sidebar --theme $theme
  shot "calendar-$theme" --demo --unlocked --menu calendar --theme $theme
  # 30/11/2026 (0.3.0, D-152): Library sections, right-click with its submenu, My Tasks, detail.
  shot "lib-projects-$theme" --demo --unlocked --tab library --lib projects --theme $theme
  shot "lib-project-$theme" --demo --unlocked --tab library --lib project --theme $theme
  shot "lib-project-tasks-$theme" --demo --unlocked --tab library --lib project-tasks --theme $theme
  shot "lib-toggle-headings-$theme" --demo --unlocked --tab library --lib toggle-headings --theme $theme
  shot "lib-callouts-$theme" --demo --unlocked --tab library --lib callouts --theme $theme
  shot "lib-tasks-root-$theme" --demo --unlocked --tab library --lib tasks-root --theme $theme
  shot "lib-calendar-tasks-$theme" --demo --unlocked --tab library --lib calendar --theme $theme
  # 0.3.1 bug: a short Library tree drew a short sidebar.
  shot "lib-page-extras-$theme" --demo --unlocked --tab library --lib page-extras --theme $theme
  shot "lib-comments-$theme" --demo --unlocked --tab library --lib comments --theme $theme
  shot "lib-history-$theme" --demo --unlocked --tab library --lib history --theme $theme
  shot "lib-blocks-$theme" --demo --unlocked --tab library --lib blocks --theme $theme
  shot "lib-synced-$theme" --demo --unlocked --tab library --lib synced --theme $theme
  shot "lib-slash-synced-$theme" --demo --unlocked --tab library --lib slash-synced --theme $theme
  shot "lib-search-$theme" --demo --unlocked --tab library --lib search --theme $theme
  shot "lib-short-$theme" --demo --unlocked --no-org --tab library --theme $theme
  shot "lib-context-$theme" --demo --unlocked --tab library --lib context --theme $theme
  shot "lib-file-glances-$theme" --demo --unlocked --tab library --lib file-glances --theme $theme
  shot "lib-page-menu-$theme" --demo --unlocked --tab library --lib page-menu --theme $theme
  shot "lib-page-menu-b-$theme" --demo --unlocked --tab library --lib page-menu-b --theme $theme
  # 01/12/2026: Full width as a box in a page's menu; comments placed by "/".
  shot "lib-context-page-$theme" --demo --unlocked --tab library --lib context-page --theme $theme
  shot "lib-comments-block-$theme" --demo --unlocked --tab library --lib comments-block --theme $theme
  # Mockup 54 (D-180, 0.3.3): moving the organization; a member's bell after the move.
  shot "move-entry-$theme" --demo --unlocked --tab settings --page server --theme $theme
  shot "move-where-$theme" --demo --unlocked --tab settings --page server --menu move-where --theme $theme
  shot "move-copy-$theme" --demo --unlocked --tab settings --page server --menu move-copy --theme $theme
  shot "move-switch-$theme" --demo --unlocked --tab settings --page server --menu move-switch --theme $theme
  shot "move-notice-$theme" --demo --unlocked --menu move-notice --theme $theme
  # Mockup 90: Settings › Server while the members follow the move.
  shot "move-card-$theme" --demo --unlocked --tab settings --page server --menu move-card --theme $theme
  shot "move-card-all-$theme" --demo --unlocked --tab settings --page server --menu move-card-all --theme $theme
  # Mockup 97 (D-304): Settings › Logs.
  shot "logs-$theme" --demo --unlocked --tab settings --page logs --theme $theme
  shot "logs-picked-$theme" --demo --unlocked --menu logs-picked --theme $theme
  shot "logs-server-$theme" --demo --unlocked --menu logs-server --theme $theme
  shot "logs-toast-$theme" --demo --unlocked --menu logs-toast --theme $theme
  # Mockup 98 (D-305): spaces by kind, Add member, People reserved.
  shot "spaces98-$theme" --demo --unlocked --tab settings --page members --menu spaces-others --theme $theme
  shot "space-add-$theme" --demo --unlocked --tab settings --page members --menu space-add --theme $theme
  shot "people-reserved-$theme" --demo --unlocked --tab settings --page members --menu people-reserved --theme $theme
  # Mockup 93 (D-300): data moved on the same machine, copies on the local network.
  shot "storage93-$theme" --demo --unlocked --tab settings --page org-backups --menu storage-93 --theme $theme
  shot "storage93-moving-$theme" --demo --unlocked --tab settings --page org-backups --menu storage-moving --theme $theme
  shot "storage93-moved-$theme" --demo --unlocked --tab settings --page org-backups --menu storage-moved --theme $theme
  shot "storage93-relocate-$theme" --demo --unlocked --tab settings --page org-backups --menu relocate --theme $theme
  shot "storage93-smb-$theme" --demo --unlocked --tab settings --page org-backups --menu copy-smb --theme $theme
  shot "storage93-nas-$theme" --demo --unlocked --tab settings --page org-backups --menu copy-nas --theme $theme
  # 21/12/2026: the move of an organization to its server, in its places only.
  shot "moved-before-$theme" --demo --unlocked --tab settings --page server --menu moved-before --theme $theme
  shot "members-not-since-$theme" --demo --unlocked --tab settings --page members --menu members-not-since --theme $theme
  # Audit of 02/12/2026: every demo state has its capture (they were reachable but never taken).
  for c in day month month-weekends team; do
    shot "cal-$c-$theme" --demo --unlocked --tab calendar --cal $c --theme $theme
  done
  for m in bell new-work people share; do
    shot "cal-$m-$theme" --demo --unlocked --tab calendar --menu $m --theme $theme
  done
  for f in board calendar grading insert new new-wide new-in options person project social templates trash workflow; do
    shot "lib-$f-$theme" --demo --unlocked --tab library --lib $f --theme $theme
  done
  shot "account-pick-google-$theme" --demo --unlocked --tab settings --page account --menu pick-google --theme $theme
  for m in place-github place-sftp; do
    shot "sync-$m-$theme" --demo --unlocked --tab settings --page sync --menu $m --theme $theme
  done
  for m in server-sms server-identity signin-work signin-work-signed signin-dialog server-update; do
    shot "$m-$theme" --demo --unlocked --tab settings --page server --menu $m --theme $theme
  done
  shot "org-import-$theme" --demo --unlocked --tab settings --page org-import --theme $theme
  shot "org-profile-$theme" --demo --unlocked --tab settings --page profile --theme $theme
  shot "no-org-vault-$theme" --demo --unlocked --no-org --theme $theme
  shot "no-org-calendar-$theme" --demo --unlocked --no-org --tab calendar --theme $theme
  shot "no-org-contacts-$theme" --demo --unlocked --no-org --tab contacts --theme $theme
  shot "cal-week-$theme" --demo --unlocked --tab calendar --cal week --theme $theme
  shot "cal-detail-$theme" --demo --unlocked --tab calendar --cal detail --theme $theme
  shot "cal-detail-task-$theme" --demo --unlocked --tab calendar --cal detail-task --theme $theme
  shot "lib-contact-field-$theme" --demo --unlocked --tab library --lib contact-field --theme $theme
  shot "lib-contact-company-$theme" --demo --unlocked --tab library --lib contact-company --theme $theme
  shot "lib-same-number-$theme" --demo --unlocked --tab library --lib same-number --theme $theme
  shot "cal-line-when-$theme" --demo --unlocked --tab calendar --cal detail-task-when --theme $theme
  shot "cal-line-people-$theme" --demo --unlocked --tab calendar --cal detail-task-people --theme $theme
  shot "cal-detail-outlook-$theme" --demo --unlocked --tab calendar --cal detail-outlook --theme $theme
  shot "cal-picked-$theme" --demo --unlocked --tab calendar --cal picked --theme $theme
  shot "cal-cleis-open-$theme" --demo --unlocked --tab calendar --cal cleis-open --theme $theme
  shot "cal-detail-google-$theme" --demo --unlocked --tab calendar --cal detail-google --theme $theme
  shot "cal-tasks-$theme" --demo --unlocked --tab calendar --cal tasks --theme $theme
  # 30/11/2026 (D-153): text shown as it looks, its bar, a simple table, the emoji picker.
  shot "lib-rich-$theme" --demo --unlocked --tab library --lib rich --theme $theme
  shot "lib-textbar-$theme" --demo --unlocked --tab library --lib textbar --theme $theme
  shot "lib-grid-menu-$theme" --demo --unlocked --tab library --lib grid-menu --theme $theme
  shot "lib-emoji-$theme" --demo --unlocked --tab library --lib emoji --theme $theme
  # 30/11/2026 (D-155): typing in place, "@" mentions, blocks selected by their handles.
  shot "lib-edit-$theme" --demo --unlocked --tab library --lib edit --theme $theme
  shot "lib-mention-$theme" --demo --unlocked --tab library --lib mention --theme $theme
  shot "lib-select-$theme" --demo --unlocked --tab library --lib select --theme $theme
  # Files (D-157): a folder's list and panel, the viewer, the protection, uploads, Settings.
  for f in files viewer viewer-sheet viewer-doc viewer-image viewer-md viewer-code viewer-edit-md viewer-pdf-text protection uploading; do
    shot "lib-$f-$theme" --demo --unlocked --tab library --lib $f --theme $theme
  done
  shot "settings-files-$theme" --demo --unlocked --tab settings --page files --theme $theme
  shot "settings-calendar-$theme" --demo --unlocked --tab settings --page calendar --theme $theme
  # 30/11/2026: a table's "+" and its Columns panel.
  # 09/12/2026 (mockups 68c to 68g): table menus, filter's next days, wrap, month views.
  for f in social-label social-cell social-void social-filter social-wrap social-month; do
    shot "lib-$f-$theme" --demo --unlocked --tab library --lib $f --theme $theme
  done
  # Mockup 68b: the small window of a fill while Cleis is locked (its own window hidden).
  shot "fill-locked-$theme" --demo --fill-locked --background --theme $theme
  for f in social-add social-columns; do
    shot "lib-$f-$theme" --demo --unlocked --tab library --lib $f --theme $theme
  done
  # 30/11/2026 (D-159): a media folder in a page, browsed there, opened; contact types.
  for f in media media-wide media-sub media-folder media-thumbs media-cards bookmark-menu bookmark-text viewer-doc viewer-word viewer-deck viewer-deck-edit viewer-present viewer-video viewer-video-menu viewer-video-ctx viewer-video-bare viewer-audio media-mini viewer-strip-off viewer-strip-peek; do
    shot "lib-$f-$theme" --demo --unlocked --tab library --lib $f --theme $theme
  done
  shot "task-project-on-$theme" --demo --unlocked --tab calendar --menu task-project-on --theme $theme
  shot "cal-event-form-$theme" --demo --unlocked --tab calendar --menu event-form --theme $theme
  shot "cal-task-form-$theme" --demo --unlocked --tab calendar --menu task-form --theme $theme
  shot "cal-task-project-$theme" --demo --unlocked --tab calendar --menu task-project --theme $theme
  shot "cal-share-calendar-$theme" --demo --unlocked --tab calendar --menu cal-share --theme $theme
  shot "settings-background-$theme" --demo --unlocked --tab settings --menu background --theme $theme
  shot "settings-background-image-$theme" --demo --unlocked --tab settings --menu background-image --theme $theme
  shot "vault-background-image-$theme" --demo --unlocked --menu background-image --theme $theme
  shot "vault-background-all-$theme" --demo --unlocked --menu background-everywhere --theme $theme
  shot "contacts-background-all-$theme" --demo --unlocked --tab contacts --menu background-everywhere --theme $theme
  shot "calendar-background-all-$theme" --demo --unlocked --tab calendar --menu background-everywhere --theme $theme
  shot "cal-task-subtasks-$theme" --demo --unlocked --tab calendar --menu task-subtasks --theme $theme
  shot "cal-task-range-$theme" --demo --unlocked --tab calendar --menu task-range --theme $theme
  shot "cal-mine-alone-$theme" --demo --unlocked --tab calendar --menu mine-alone --theme $theme
  shot "cal-filter-$theme" --demo --unlocked --tab calendar --menu cal-filter --theme $theme
  # Mockup 84c: the span's menu, Split view by person and by group, the hours' scale.
  shot "cal-span-$theme" --demo --unlocked --tab calendar --menu cal-span --theme $theme
  shot "cal-span-scale-$theme" --demo --unlocked --tab calendar --menu cal-span-scale --theme $theme
  shot "cal-split-$theme" --demo --unlocked --tab calendar --cal split --theme $theme
  shot "cal-split-group-$theme" --demo --unlocked --tab calendar --cal split-group --theme $theme
  # Mockup 84g: the transfer of My calendar and Team planning.
  shot "cal-transfer-$theme" --demo --unlocked --tab calendar --menu transfer --theme $theme
  # Mockup 86: a sync's message framed green, its error red.
  shot "toast-synced-$theme" --demo --unlocked --tab calendar --menu toast-synced --theme $theme
  shot "leave-$theme" --demo --unlocked --tab contacts --menu leave --theme $theme
  shot "leave-sending-$theme" --demo --unlocked --tab contacts --menu leave-sending --theme $theme
  shot "leave-lock-$theme" --demo --unlocked --tab contacts --menu leave-lock --theme $theme
  shot "toast-failed-$theme" --demo --unlocked --tab calendar --menu toast-failed --theme $theme
  # Mockup 85a: Add a phone, its code; a phone asking with its words.
  shot "add-phone-$theme" --demo --unlocked --tab settings --page devices --menu add-phone --theme $theme
  shot "add-phone-asking-$theme" --demo --unlocked --tab settings --page devices --menu add-phone-asking --theme $theme
  shot "cal-hours-swept-$theme" --demo --unlocked --tab calendar --cal day-hours --menu hours-swept --theme $theme
  shot "cal-week-hours-$theme" --demo --unlocked --tab calendar --cal week-hours --theme $theme
  shot "cal-none-$theme" --demo --unlocked --no-org --tab calendar --menu cal-none --theme $theme
  shot "cal-none-connect-$theme" --demo --unlocked --no-org --tab calendar --menu cal-none-connect --theme $theme
  shot "cal-ctx-sidebar-$theme" --demo --unlocked --tab calendar --menu ctx-cal-sidebar --theme $theme
  shot "cal-ctx-mine-$theme" --demo --unlocked --tab calendar --menu ctx-cal-mine --theme $theme
  shot "cal-delete-local-$theme" --demo --unlocked --tab calendar --menu delete-local --theme $theme
  shot "cal-ics-import-$theme" --demo --unlocked --tab calendar --menu ics-import --theme $theme
  shot "search-all-$theme" --demo --unlocked --tab library --menu search-all --theme $theme
  shot "cal-ctx-card-$theme" --demo --unlocked --tab calendar --menu ctx-cal-card --theme $theme
  shot "viewer-html-$theme" --demo --unlocked --tab library --lib viewer-html --theme $theme
  shot "viewer-html-code-$theme" --demo --unlocked --tab library --lib viewer-html-code --theme $theme
  shot "lib-select-rows-$theme" --demo --unlocked --tab library --lib select-rows --theme $theme
  # D-164 mockups: the new fields, the relation's picker, the kinds offered, a rollup's settings.
  for f in fields relation-pick projects-add rollup-settings gallery list timeline; do
    shot "lib-$f-$theme" --demo --unlocked --tab library --lib $f --theme $theme
  done
  # D-161: folded headings, the sidebar's toggle and ctx menus.
  shot "ctx-contacts-sidebar-$theme" --demo --unlocked --menu ctx-contacts-sidebar --theme $theme
  for m in contact-label-menu contact-fields contact-field contact-trades contact-trade-menu contact-trash contact-customize contact-filter contact-import contact-import-review contact-import-file vault-picked contacts-picked cal-search contact-linked contact-version subscribe settings-outside settings-rename form-calendar form-teams settings-connect settings-colour settings-wheel subscribe-wheel; do
    shot "$m-$theme" --demo --unlocked --menu $m --theme $theme
  done
  shot "customize-$theme" --demo --unlocked --menu customize --theme $theme
  shot "toast-$theme" --demo --unlocked --tab calendar --menu toast --theme $theme
  shot "ctx-member-$theme" --demo --unlocked --tab settings --page members --menu ctx-member --theme $theme
  shot "vault-tabs-org-$theme" --demo --unlocked --two-orgs --theme $theme
  shot "vault-tabs-personal-$theme" --demo --unlocked --two-orgs --vault-tab personal --theme $theme
  shot "vault-tabs-settings-$theme" --demo --unlocked --two-orgs --tab settings --theme $theme
  shot "health-vault-$theme" --demo --unlocked --two-orgs --tab health --menu health-vault --theme $theme
  shot "confirm-remove-$theme" --demo --unlocked --tab settings --page members --menu confirm-remove --theme $theme
  # Audit of 09/12/2026: states the demo knew and no capture took.
  shot "member-device-$theme" --demo --unlocked --tab settings --page members --menu device --theme $theme
  shot "member-device-code-$theme" --demo --unlocked --tab settings --page members --menu device-code --theme $theme
  shot "cal-group-$theme" --demo --unlocked --tab calendar --menu group --theme $theme
  shot "policy-tabs-$theme" --demo --unlocked --tab settings --page policy --menu policy-tabs --theme $theme
  for m in update-log update-done update-failed; do
    shot "server-$m-$theme" --demo --unlocked --tab settings --page server --menu $m --theme $theme
  done
  for f in block-menu-table block-menu-text plus plus-page table-in-page table-wide view-ctx; do
    shot "lib-$f-$theme" --demo --unlocked --tab library --lib $f --theme $theme
  done
done
echo "captures in $out"
if [ ${#failed[@]} -gt 0 ]; then
  echo "failed: ${failed[*]}" >&2
  exit 1
fi
