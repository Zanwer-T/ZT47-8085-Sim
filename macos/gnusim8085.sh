#!/usr/bin/env bash
set -e
BUNDLE_MACOS_DIR="$(cd "$(dirname "$0")" && pwd)"
BUNDLE_CONTENTS="$(cd "$BUNDLE_MACOS_DIR/.." && pwd)"
BUNDLE_RES="$BUNDLE_CONTENTS/Resources"

export GSETTINGS_SCHEMA_DIR="$BUNDLE_RES/share/glib-2.0/schemas${GSETTINGS_SCHEMA_DIR:+:$GSETTINGS_SCHEMA_DIR}"
export XDG_DATA_DIRS="$BUNDLE_RES/share:${XDG_DATA_DIRS:-/opt/homebrew/share:/usr/local/share:/usr/share}"
if [ -f "$BUNDLE_CONTENTS/libs/gdk-pixbuf-2.0/loaders.cache" ]; then
  export GDK_PIXBUF_MODULE_FILE="$BUNDLE_CONTENTS/libs/gdk-pixbuf-2.0/loaders.cache"
fi
export DYLD_FALLBACK_LIBRARY_PATH="$BUNDLE_CONTENTS/libs:${DYLD_FALLBACK_LIBRARY_PATH:-/opt/homebrew/lib:/usr/local/lib}"

exec "$BUNDLE_MACOS_DIR/gnusim8085" "$@"
