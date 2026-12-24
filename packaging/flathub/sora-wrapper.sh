#!/usr/bin/env sh
set -eu
export LD_LIBRARY_PATH="/app/extra/sora${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
# Flatpak already isolates the app via bubblewrap; Chromium's nested
# SUID/userns sandbox cannot run inside Flatpak and would crash on launch.
export SORA_NO_SANDBOX=1
exec /app/extra/sora/sora-app --no-sandbox --no-zygote "$@"
