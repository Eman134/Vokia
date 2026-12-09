#!/bin/bash
# Roteiro da Etapa 13 (campo de pedido e @). Uso a partir de desktop/: bash e2e/campo-pedido-rodar.sh
# App com o CLI falso e portas próprias: Vite 1441, CDP 9243. mencoes.cdp.mjs depende do chip (modelo antigo) e só roda com RODAR_MENCOES=1.
set -u
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
. "$ROOT/e2e/limpeza-comum.sh"
IDENTIFIER=com.vokia.desktop.e2e-campo
e2e_isolar "$IDENTIFIER"
OUT="$ROOT/e2e/evidencias-campo-pedido"
LOG="$OUT/rodar.log"
TAURI_CONFIG='{"identifier":"'"$IDENTIFIER"'","build":{"beforeDevCommand":"npx vite --port 1441 --strictPort","devUrl":"http://localhost:1441"}}'
mkdir -p "$OUT"
: > "$LOG"

trap e2e_limpar EXIT
(cd e2e/fake-claude && rustc -O claude-shim.rs -o claude.exe) >> "$LOG" 2>&1 || { echo "BUILD_SHIM_FALHOU" >> "$LOG"; exit 1; }
export PATH="$ROOT/e2e/fake-claude:$PATH"
export FAKE_CLAUDE_DIR="$OUT/fake"
mkdir -p "$FAKE_CLAUDE_DIR"

start_app() {
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9243" \
    npx tauri dev --config src-tauri/tauri.dev.conf.json --config "$TAURI_CONFIG" > "$OUT/tauri-$1.log" 2>&1 &
  APP_PID=$!
  echo "APP_START $1 $(date +%T)" >> "$LOG"
  for _ in $(seq 1 240); do
    curl -s -m 2 http://127.0.0.1:9243/json/list | grep -q 'localhost:1441' && break
    sleep 3
  done
  echo "CDP_UP $(date +%T)" >> "$LOG"
}

stop_app() {
  taskkill //PID "$(cat /proc/$APP_PID/winpid)" //T //F >> "$LOG" 2>&1
}

export CAMPO_CDP_PORT=9243 CAMPO_APP_URL=http://localhost:1441

if [ "${RODAR_MENCOES:-0}" = "1" ]; then
  start_app mencoes
  echo '{}' > "$FAKE_CLAUDE_DIR/fake-config.json"
  MENCOES_CDP_PORT=9243 MENCOES_APP_URL=http://localhost:1441 node e2e/mencoes.cdp.mjs "$OUT/mencoes" >> "$LOG" 2>&1
  echo "MENCOES_DONE exit=$? $(date +%T)" >> "$LOG"
  stop_app
fi

start_app campo
SHARED_SCENARIOS="${CAMPO_SCENARIOS:-placeholders menu confirmacao destino agentlist espelho ocupado fila tela erro-placeholder}"
for scenario in ${SHARED_SCENARIOS//canal/}; do
  node e2e/campo-pedido.cdp.mjs "$scenario" >> "$LOG" 2>&1
  echo "SCENARIO_DONE $scenario exit=$? $(date +%T)" >> "$LOG"
done
stop_app
# O cenário canal troca o projeto da tela e precisa do status em repouso: roda num app novo.
if [ -z "${CAMPO_SCENARIOS:-}" ] || [[ " ${CAMPO_SCENARIOS} " == *" canal "* ]]; then
  start_app canal
  node e2e/campo-pedido.cdp.mjs canal >> "$LOG" 2>&1
  echo "SCENARIO_DONE canal exit=$? $(date +%T)" >> "$LOG"
  stop_app
fi
echo "CHAIN_EXIT $(date +%T)" >> "$LOG"
