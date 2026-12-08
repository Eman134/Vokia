#!/bin/bash
# E2E do estado/status (stub do IPC do Tauri no próprio script). Uso a partir de desktop/: bash e2e/estado-rodar.sh
# Vite na 1487 e Edge headless com CDP na 9287; só esses dois processos são parados no fim.
set -u
cd "$(dirname "$0")/.." || exit 9
OUT="e2e/evidencias-estado"
VITE_PORT=1487
CDP_PORT=9287
EDGE="/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
mkdir -p "$OUT"
rm -rf "$OUT/edge-profile"

npx vite --port $VITE_PORT --strictPort > "$OUT/vite.log" 2>&1 &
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

# Aquece o Vite: a primeira compilação leva mais que a espera do roteiro.
curl -s -m 60 "http://localhost:$VITE_PORT/src/main.ts" > /dev/null

ESTADO_CDP_PORT=$CDP_PORT ESTADO_APP_URL="http://localhost:$VITE_PORT/" node e2e/estado.cdp.mjs "$OUT" | tee "$OUT/run.log"
exit "${PIPESTATUS[0]}"
