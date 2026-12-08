#!/bin/bash
# Etapa 40 (Página Planos). Uso a partir de desktop/: bash e2e/planos-rodar.sh
# Vite de teste (mocks do Tauri) na 4191 e Edge headless com CDP na 9347; só esses dois processos são parados no fim.
set -u
cd "$(dirname "$0")/.." || exit 9
OUT="${PLANOS_OUT:-e2e/evidencias-planos-40}"
VITE_PORT=${PLANOS_VITE_PORT:-4191}
CDP_PORT=${PLANOS_CDP_PORT:-9347}
EDGE="/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
mkdir -p "$OUT"
rm -rf "$OUT/edge-profile"

npx vite --config e2e/vite.telas.config.ts --port $VITE_PORT --strictPort > "$OUT/vite.log" 2>&1 &
VITE_PID=$!
"$EDGE" --headless=new --remote-debugging-port=$CDP_PORT --user-data-dir="$(cygpath -w "$PWD/$OUT/edge-profile")" about:blank > "$OUT/edge.log" 2>&1 &
EDGE_PID=$!

stop_own() {
  for pid in "$VITE_PID" "$EDGE_PID"; do
    winpid=$(cat "/proc/$pid/winpid" 2>/dev/null) && taskkill //PID "$winpid" //T //F > /dev/null 2>&1
  done
}
trap stop_own EXIT

for _ in $(seq 1 60); do
  curl -s -m 2 "http://127.0.0.1:$CDP_PORT/json/list" | grep -q webSocketDebuggerUrl && curl -s -m 2 "http://localhost:$VITE_PORT/" > /dev/null && break
  sleep 1
done

PLANOS_RESULT_FILE="${PLANOS_RESULT_FILE:-e2e/RESULTADO-planos-40.md}" PLANOS_CDP_PORT=$CDP_PORT PLANOS_APP_URL="http://localhost:$VITE_PORT/" node e2e/planos.cdp.mjs "$OUT" | tee "$OUT/run.log"
exit "${PIPESTATUS[0]}"
