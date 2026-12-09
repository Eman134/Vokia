#!/bin/bash
# Roteiro da Etapa 14 (comandos com /). Uso a partir de desktop/: bash e2e/comandos-rodar.sh
# App com o CLI falso e portas próprias: Vite 1441, CDP 9243.
set -u
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
. "$ROOT/e2e/limpeza-comum.sh"
IDENTIFIER=com.vokia.desktop.e2e-comandos
e2e_isolar "$IDENTIFIER"
OUT="$ROOT/e2e/evidencias-comandos"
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

export COMANDOS_CDP_PORT=9243 COMANDOS_APP_URL=http://localhost:1441

start_app comandos
for scenario in lista gatilho teclado expansao arroba destaque; do
  node e2e/comandos.cdp.mjs "$scenario" >> "$LOG" 2>&1
  echo "SCENARIO_DONE $scenario exit=$? $(date +%T)" >> "$LOG"
done
stop_app
echo "CHAIN_EXIT $(date +%T)" >> "$LOG"
