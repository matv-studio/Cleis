# dmgbuild settings for Cleis's disk image (mockups 51c, 51d, validated 28/11/2026; D-116).
# Used by .github/workflows/release.yml:
#   dmgbuild -s packaging/macos/dmg_settings.py -D app=stage/Cleis.app \
#     -D pane="stage/Privacy & Security.webloc" -D background=bg.tiff "Cleis X.Y.Z" out.dmg
# The icon places match DMG_ICONS in design/maquettes/js/screens.js (icon size 88).
import os.path

app = defines["app"]  # noqa: F821 (given by dmgbuild)
pane = defines["pane"]  # noqa: F821
background = defines["background"]  # noqa: F821

format = "UDZO"
filesystem = "HFS+"
files = [app, pane]
symlinks = {"Applications": "/Applications"}
hide_extensions = [os.path.basename(pane)]

default_view = "icon-view"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
show_icon_preview = False
include_icon_view_settings = True
include_list_view_settings = False

window_rect = ((200, 200), (660, 500))
icon_size = 88
text_size = 12
arrange_by = None
label_pos = "bottom"
icon_locations = {
    os.path.basename(app): (200, 122),
    "Applications": (460, 122),
    os.path.basename(pane): (553, 322),
}
