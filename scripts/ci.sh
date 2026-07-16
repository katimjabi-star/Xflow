#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

bash scripts/fetch_models.sh
bash scripts/fetch_eval_data.sh
STUB="${STUB:-0}" STRICT="${STRICT:-0}" bash harness/run_all.sh

if [ -d bindings/web/node_modules ] || command -v npm >/dev/null 2>&1; then
  (cd bindings/web && npm install --no-fund --no-audit && npm run smoke)
fi

if [ "${RUN_UX_GATES:-0}" = "1" ]; then
  (cd demos/web && npm install --no-fund --no-audit && npx playwright install chromium && npx playwright test)
fi

if [ "${RUN_ANDROID:-0}" = "1" ]; then
  (cd demos/android && ./gradlew assembleDebug test)
fi

echo "ci complete"
