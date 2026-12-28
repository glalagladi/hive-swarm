#!/usr/bin/env bash
set -euo pipefail

output=${HIVE_RUNTIME_LAUNCHER:?HIVE_RUNTIME_LAUNCHER is required}
binary=${HIVE_BINARY:?HIVE_BINARY is required}
umask 077
{
    printf '#!/usr/bin/env bash\nset -euo pipefail\n'
    for name in PATH LD_LIBRARY_PATH XDG_DATA_DIRS GSETTINGS_SCHEMAS_PATH GIO_EXTRA_MODULES GIO_MODULE_DIR GDK_PIXBUF_MODULE_FILE LIBGL_DRIVERS_PATH __EGL_VENDOR_LIBRARY_FILENAMES; do
        if [[ -v "$name" ]]; then
            printf 'export %s=%q\n' "$name" "${!name}"
        fi
    done
    printf 'exec %q "$@"\n' "$binary"
} >"$output"
chmod 0700 "$output"
