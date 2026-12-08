#!/bin/bash
# Driver dos E2E visuais por CDP. Não é chamado direto: veja frontend-planos-artefatos-rodar.sh e fluxo-orquestracao-visual-rodar.sh.
# Variáveis exigidas: E2E_NAME, E2E_SCRIPT, IDENTIFIER, VITE_PORT, CDP_PORT.
# Sobe o app Tauri real com identificador isolado (outro app_data_dir e outro mutex), roda o roteiro e encerra só a árvore que subiu.
# O build usa outro diretório de alvo do cargo: um vokia.exe de dev já aberto trava o binário do alvo padrão.
set -u
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
OUT="$ROOT/e2e/evidencias-$E2E_NAME"
LOG="$OUT/rodar.log"
mkdir -p "$OUT"
rm -f "$OUT"/*.png "$OUT/checks.jsonl"
: > "$LOG"

for port in "$VITE_PORT" "$CDP_PORT"; do
  if netstat -ano | grep -q ":$port .*LISTENING"; then
    echo "PORTA_OCUPADA $port" | tee -a "$LOG"
    exit 8
  fi
done

export CARGO_TARGET_DIR="${E2E_CARGO_TARGET_DIR:-$LOCALAPPDATA/Temp/vokia-e2e-frontend-target}"
export CDP_PORT APP_URL="http://localhost:$VITE_PORT" OUT_DIR="$OUT"
DATA_DIR="${APPDATA}/${IDENTIFIER}"
case "$DATA_DIR" in *"$IDENTIFIER") rm -rf "$DATA_DIR" ;; *) echo "IDENTIFICADOR_INVALIDO" | tee -a "$LOG"; exit 9 ;; esac

TAURI_CONFIG="{\"identifier\":\"$IDENTIFIER\",\"build\":{\"beforeDevCommand\":\"npx vite --port $VITE_PORT --strictPort\",\"devUrl\":\"http://localhost:$VITE_PORT\"}}"
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$CDP_PORT" \
  npx tauri dev --no-watch --config src-tauri/tauri.dev.conf.json --config "$TAURI_CONFIG" > "$OUT/tauri.log" 2>&1 &
APP_PID=$!

stop_app() { taskkill //PID "$(cat /proc/$APP_PID/winpid)" //T //F >> "$LOG" 2>&1; }
trap stop_app EXIT

APP_UP=0
for _ in $(seq 1 400); do
  curl -s -m 2 "http://127.0.0.1:$CDP_PORT/json/list" | grep -q "localhost:$VITE_PORT" && { APP_UP=1; break; }
  grep -qE "could not compile|error\[E[0-9]+\]" "$OUT/tauri.log" 2>/dev/null && { echo "APP_BUILD_FALHOU" | tee -a "$LOG"; break; }
  sleep 3
done
[ "$APP_UP" = 1 ] || { echo "APP_NAO_SUBIU" | tee -a "$LOG"; exit 9; }

node "e2e/$E2E_SCRIPT" | tee "$OUT/run.log"
exit "${PIPESTATUS[0]}"
