#!/bin/bash
# Configurações em modal. Uso a partir de desktop/: bash e2e/configuracoes-modal-rodar.sh
# Vite (o roteiro injeta o IPC do Tauri na página) na 4198 e Edge headless com CDP na 9358; só esses dois processos são parados no fim.
set -u
cd "$(dirname "$0")/.." || exit 9
OUT="e2e/evidencias-configuracoes-modal"
VITE_PORT=4198
CDP_PORT=9358
EDGE="/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
for port in "$VITE_PORT" "$CDP_PORT"; do
  if netstat -ano | grep -q ":$port .*LISTENING"; then echo "PORTA_OCUPADA $port"; exit 8; fi
done
mkdir -p "$OUT"
PROFILE="$(mktemp -d)"

npx vite --port $VITE_PORT --strictPort > "$OUT/vite.log" 2>&1 &
VITE_PID=$!
"$EDGE" --headless=new --remote-debugging-port=$CDP_PORT --user-data-dir="$(cygpath -w "$PROFILE")" about:blank > "$OUT/edge.log" 2>&1 &
EDGE_PID=$!

stop_own() {
  for pid in "$VITE_PID" "$EDGE_PID"; do
    winpid=$(cat "/proc/$pid/winpid" 2>/dev/null) && taskkill //PID "$winpid" //T //F > /dev/null 2>&1
  done
}
clean_up() {
  stop_own
  sleep 1
  rm -rf "$PROFILE"
}
trap clean_up EXIT

for _ in $(seq 1 150); do
  curl -s -m 2 "http://127.0.0.1:$CDP_PORT/json/list" | grep -q webSocketDebuggerUrl && curl -s -m 2 "http://localhost:$VITE_PORT/" > /dev/null && break
  sleep 0.3
done

# O Edge abre em about:blank: navega para o app antes de conectar.
curl -s -m 5 -X PUT "http://127.0.0.1:$CDP_PORT/json/new?http://localhost:$VITE_PORT/" > /dev/null
MODAL_CDP_PORT=$CDP_PORT MODAL_APP_URL="http://localhost:$VITE_PORT/" node e2e/configuracoes-modal.cdp.mjs "$OUT" | tee "$OUT/run.log"
exit "${PIPESTATUS[0]}"
