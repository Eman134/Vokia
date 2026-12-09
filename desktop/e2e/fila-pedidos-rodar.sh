#!/bin/bash
# Roteiro da Etapa 1 (fila de pedidos). Uso a partir de desktop/: bash e2e/fila-pedidos-rodar.sh
# App com o CLI falso e portas próprias: Vite 1461, CDP 9263. Depois roda a regressão do campo de pedido (campo-pedido-rodar.sh, portas 1441/9243).
# mencoes.cdp.mjs depende do chip (modelo antigo) e só roda com RODAR_MENCOES=1, repassado à regressão.
set -u
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
. "$ROOT/e2e/limpeza-comum.sh"
IDENTIFIER=com.vokia.desktop.e2e-fila
e2e_isolar "$IDENTIFIER"
OUT="$ROOT/e2e/evidencias-fila-pedidos"
LOG="$OUT/rodar.log"
TAURI_CONFIG='{"identifier":"'"$IDENTIFIER"'","build":{"beforeDevCommand":"npx vite --port 1461 --strictPort","devUrl":"http://localhost:1461"}}'
mkdir -p "$OUT/runs"
rm -f "$OUT"/runs/*.json
: > "$LOG"

trap e2e_limpar EXIT
(cd e2e/fake-claude && rustc -O claude-shim.rs -o claude.exe) >> "$LOG" 2>&1 || { echo "BUILD_SHIM_FALHOU" >> "$LOG"; exit 1; }
export PATH="$ROOT/e2e/fake-claude:$PATH"
export FAKE_CLAUDE_DIR="$OUT/fake"
mkdir -p "$FAKE_CLAUDE_DIR"

start_app() {
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9263" \
    npx tauri dev --config src-tauri/tauri.dev.conf.json --config "$TAURI_CONFIG" > "$OUT/tauri.log" 2>&1 &
  APP_PID=$!
  echo "APP_START $(date +%T)" >> "$LOG"
  for _ in $(seq 1 240); do
    curl -s -m 2 http://127.0.0.1:9263/json/list | grep -q 'localhost:1461' && break
    sleep 3
  done
  echo "CDP_UP $(date +%T)" >> "$LOG"
}

stop_app() {
  taskkill //PID "$(cat /proc/$APP_PID/winpid)" //T //F >> "$LOG" 2>&1
}

start_app
for scenario in ${FILA_CENARIOS:-ordem remover editar corrida erro autoscroll}; do
  node e2e/fila-pedidos.cdp.mjs "$scenario" >> "$LOG" 2>&1
  echo "SCENARIO_DONE $scenario exit=$? $(date +%T)" >> "$LOG"
done
stop_app

[ "${RODAR_REGRESSAO:-0}" = "1" ] && bash e2e/campo-pedido-rodar.sh
echo "REGRESSAO_DONE $(date +%T)" >> "$LOG"
echo "CHAIN_EXIT $(date +%T)" >> "$LOG"
