#!/usr/bin/env sh
set -eu
export LD_LIBRARY_PATH="/app/extra/weasel${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
# Prefer zypak-wrapper so Chromium's multi-process renderer sandbox remains active inside Flatpak.
if command -v zypak-wrapper >/dev/null 2>&1; then
  exec zypak-wrapper /app/extra/weasel/weasel-app "$@"
fi
# Fallback only if zypak is unavailable in the runtime.
echo "[WEASEL-SECURITY] Warning: zypak-wrapper not found; launching without Chromium inner sandbox." >&2
export WEASEL_NO_SANDBOX=1
exec /app/extra/weasel/weasel-app --no-sandbox --no-zygote "$@"
