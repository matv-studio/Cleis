#!/bin/bash
# Captures the phone's screens (D-282): the desktop runner `cleis-mobile` in a 390 × 844
# window under a virtual X display (same method as appshots.sh). Output: target/mobile-captures/.
# ONLY="vault item" takes only those.
set -e
root=$(cd "$(dirname "$0")/../.." && pwd)
cargo build -q -p cleis-mobile --manifest-path "$root/Cargo.toml"
out="$root/target/mobile-captures"; mkdir -p "$out"
failed=()
shot() { # name, args...
  local name=$1; shift
  if [ -n "$ONLY" ] && [[ " $ONLY " != *" $name "* ]]; then return; fi
  local screen=390x844
  [[ "$*" =~ --size\ ([0-9]+x[0-9]+) ]] && screen=${BASH_REMATCH[1]}
  if ! xvfb-run -a -s "-screen 0 ${screen}x24" bash -c "
      '$root/target/debug/cleis-mobile' $* >/dev/null 2>&1 & pid=\$!
      drawn=0
      for i in \$(seq 1 60); do
        sleep 0.5
        kill -0 \$pid 2>/dev/null || exit 3
        import -window root /tmp/mobileshot-probe.png 2>/dev/null || continue
        sd=\$(convert /tmp/mobileshot-probe.png -format '%[fx:standard_deviation>0.02]' info: 2>/dev/null)
        if [ \"\$sd\" = 1 ]; then drawn=\$((drawn+1)); else drawn=0; fi
        [ \$drawn -ge 3 ] && break
      done
      [ \$drawn -ge 3 ] || { kill \$pid; exit 4; }
      sleep 1
      import -window root '$out/$name.png'
      kill \$pid"; then
    failed+=("$name")
  fi
}
shot unlock
shot vault --unlocked
shot item --unlocked --open GitHub
shot filters --unlocked --sheet filters
shot place --unlocked --sheet place
shot more --unlocked --tab more
shot swipe-left --unlocked --swipe GitHub:-140
shot swipe-full --unlocked --swipe Figma:260
shot contacts --unlocked --tab contacts
shot contact --unlocked --contact "'Clara Fontaine'"
shot contact-filters --unlocked --tab contacts --sheet filters
shot contact-swipe --unlocked --swipe "'Clara Fontaine':-140"
shot swipe-settings --unlocked --page swipe
shot swipe-vault --unlocked --page swipe-vault
shot swipe-pick --unlocked --page swipe-vault --sheet pick
shot cal-day --unlocked --tab calendar
shot cal-week --unlocked --cal week
shot cal-month --unlocked --cal month
shot cal-event --unlocked --event "'Call with Example Print'"
shot cal-task --unlocked --task "'Homepage wireframes'"
shot cal-tasks --unlocked --cal tasks
shot cal-tasks-swipe --unlocked --cal tasks --swipe-task "'Book the venue':-70"
shot cal-place --unlocked --tab calendar --sheet place
shot cal-filters --unlocked --tab calendar --sheet filters
shot form-new --unlocked --form event
shot form-edit --unlocked --form edit
shot form-task --unlocked --form task
shot form-date --unlocked --form event --pick date
shot form-start --unlocked --form edit --pick start
shot form-people --unlocked --form edit --pick people
shot welcome --welcome
shot welcome-waiting --welcome --waiting
shot more-sync --unlocked --tab more
shot sync --unlocked --page sync
shot more-org --unlocked --page more-org
shot org --unlocked --page org
shot item-full --unlocked --open Figma
shot item-edit --unlocked --edit Figma
shot item-new --unlocked --new-item
shot item-generator --unlocked --new-item --sheet generator
shot item-where --unlocked --edit Figma --sheet where
shot item-add-field --unlocked --edit Figma --sheet add-field
shot item-hold --unlocked --hold Figma
shot item-move --unlocked --open Figma --sheet move
shot item-history --unlocked --history Figma
shot search-all --unlocked --search cla
shot health --unlocked --page health
shot security --unlocked --page security
shot appearance --unlocked --page appearance --look light
shot vault-light --unlocked --look light
shot item-light --unlocked --open GitHub --look light
shot contacts-light --unlocked --tab contacts --look light
shot cal-light --unlocked --tab calendar --look light
shot language --unlocked --page language --lang fr
shot vault-fr --unlocked --lang fr
shot item-fr --unlocked --open GitHub --lang fr
shot more-fr --unlocked --tab more --lang fr
shot contacts-fr --unlocked --tab contacts --lang fr
shot cal-fr --unlocked --tab calendar --lang fr
shot lib-fr --unlocked --tab library --lang fr
shot edit-fr --unlocked --edit Figma --lang fr
shot health-fr --unlocked --page health --lang fr
shot welcome-fr --welcome --lang fr
shot team --unlocked --page team
shot team-day --unlocked --page team-day
shot team-place --unlocked --page team --sheet place
shot cal-invite --unlocked --page invite
shot lib-home --unlocked --tab library
shot lib-table --unlocked --lib Projects
shot lib-board --unlocked --lib Projects --lib-board
shot lib-show --unlocked --lib Projects --sheet lib-show
shot lib-row --unlocked --lib "'Site redesign'"
shot lib-page --unlocked --lib "'Studio handbook'"
shot lib-edit --unlocked --lib "'Studio handbook'" --lib-edit
shot lib-insert --unlocked --lib "'Studio handbook'" --lib-edit --sheet insert
shot lib-folder --unlocked --lib Workflows
shot welcome-join --welcome --join
# 85a (D-292): this phone added from a computer.
shot pair-camera --welcome --pair camera
shot pair-typing --welcome --pair typing
shot pair-asking --welcome --pair asking
shot pair-added --welcome --pair added
shot conflict-item --unlocked --conflict Figma
shot conflict --unlocked --conflict Figma --conflict-open
shot tablet --unlocked --size 1180x820 --open Figma
echo "captures in $out"
if [ ${#failed[@]} -gt 0 ]; then echo "failed: ${failed[*]}"; exit 1; fi
