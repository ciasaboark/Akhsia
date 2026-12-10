#!/bin/bash
# Starts the private X session that gives documentation screenshots with real popups, rounded corners and drop shadows,
# in the theme of the user's own desktop, and with no mouse cursor.
#
# Usage: start-session.sh WORKDIR
# Run the app with the environment printed at the end, and capture with:
#        convert xwd:WORKDIR/fb/Xvfb_screen0 out.png      (NOT `import -window root`, which misses the compositor)
set -e
W=${1:?work dir}; mkdir -p "$W/fb" "$W/settings/glib-2.0/settings" "$W/icons/blank/cursors"
export DISPLAY=:95

# 1. The theme: copy the user's own desktop settings (read only) into a private key file, so that the real settings
#    are never touched. Colour scheme, accent colour, icon theme, fonts, text scale and the window button layout.
KEYFILE="$W/settings/glib-2.0/settings/keyfile"
{
  echo "[org/gnome/desktop/interface]"
  for key in color-scheme gtk-theme icon-theme accent-color font-name document-font-name monospace-font-name text-scaling-factor enable-animations; do
    value=$(gsettings get org.gnome.desktop.interface "$key" 2>/dev/null) && echo "$key=$value"
  done
  echo "cursor-theme='blank'"
  echo "[org/gnome/desktop/wm/preferences]"
  for key in theme button-layout; do
    value=$(gsettings get org.gnome.desktop.wm.preferences "$key" 2>/dev/null) && echo "$key=$value"
  done
  echo "[org/gnome/metacity]"
  echo "compositor='none'"
} > "$KEYFILE"

# GTK takes the window button layout from its own settings file under the same config folder, and the app reads
# it from there: Close on the left, as on this desktop.
LAYOUT=$(gsettings get org.gnome.desktop.wm.preferences button-layout 2>/dev/null | tr -d "'")
mkdir -p "$W/settings/gtk-4.0" "$W/settings/gtk-3.0"
printf '[Settings]\ngtk-decoration-layout=%s\n' "${LAYOUT:-appmenu:close}" | tee "$W/settings/gtk-4.0/settings.ini" > "$W/settings/gtk-3.0/settings.ini"

# 2. A cursor theme whose every cursor is one transparent pixel, so the pointer is not in the picture.
convert -size 1x1 xc:none "$W/icons/blank/blank.png"
echo "1 0 0 blank.png" > "$W/icons/blank/blank.cfg"
(cd "$W/icons/blank" && xcursorgen blank.cfg cursors/left_ptr)
printf '[Icon Theme]\nName=blank\n' > "$W/icons/blank/index.theme"
for name in $(ls /usr/share/icons/Adwaita/cursors /usr/share/icons/Yaru/cursors 2>/dev/null | grep -v ':' | sort -u); do
  [ -e "$W/icons/blank/cursors/$name" ] || ln -s left_ptr "$W/icons/blank/cursors/$name"
done

# 3. The X session: a framebuffer file that holds the real pixels, a white root pixmap, a window manager that GTK draws
#    shadows for, and the compositor that makes the popups transparent.
Xvfb :95 -screen 0 1600x1000x24 -fbdir "$W/fb" >/dev/null 2>&1 &
sleep 2
export XCURSOR_PATH="$W/icons" XCURSOR_THEME=blank
xsetroot -cursor_name left_ptr || true
convert -size 1600x1000 xc:white "$W/white.png"; convert -size 1600x1000 xc:black "$W/black.png"
GSETTINGS_BACKEND=keyfile XDG_CONFIG_HOME="$W/settings" setsid metacity >/dev/null 2>&1 < /dev/null &
sleep 2
# The window manager resets the root background when it starts, so the white one is set after it.
feh --no-fehbg --bg-fill "$W/white.png"
printf 'backend = "xrender";\nshadow = false;\nfading = false;\nvsync = false;\n' > "$W/picom.conf"
setsid picom --config "$W/picom.conf" >/dev/null 2>&1 < /dev/null &
sleep 2
cat <<MSG
session ready on :95. Start the app with:
  DISPLAY=:95 GDK_BACKEND=x11 WAYLAND_DISPLAY= GTK_CSD=1 GDK_DEBUG=no-portals \\
  GSETTINGS_BACKEND=keyfile XDG_CONFIG_HOME=<app config>  ... but keep the key file: the settings live in
  \$XDG_CONFIG_HOME/glib-2.0/settings/keyfile, so copy $KEYFILE there, or set XDG_CONFIG_HOME=$W/settings and use
  XDG_DATA_HOME / XDG_CACHE_HOME for the app's own files. Also set XCURSOR_PATH=$W/icons XCURSOR_THEME=blank.
MSG
