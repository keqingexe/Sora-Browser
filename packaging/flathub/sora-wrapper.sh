#!/usr/bin/env sh
set -eu
export LD_LIBRARY_PATH="/app/extra/sora:${LD_LIBRARY_PATH:-}"
if [ "${SORA_NO_SANDBOX:-0}" = "1" ]; then
  exec /app/extra/sora/sora-app --no-sandbox --no-zygote "$@"
fi
exec /app/extra/sora/sora-app "$@"
