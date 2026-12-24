#!/usr/bin/env sh
set -eu
export LD_LIBRARY_PATH="/app/extra/weasel${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
# Flatpak already isolates the app via bubblewrap; Chromium's nested
# SUID/userns sandbox cannot run inside Flatpak and would crash on launch.
export WEASEL_NO_SANDBOX=1
exec /app/extra/weasel/weasel-app --no-sandbox --no-zygote "$@"
