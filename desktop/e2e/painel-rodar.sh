#!/bin/bash
# Roteiros das Etapas 17 e 19 com o CLI falso. Uso a partir de desktop/: bash e2e/painel-rodar.sh decisoes|agora [sem-acao]
# sem-acao: controle negativo; o roteiro não dispara a ação sob teste e as verificações de efeito precisam FALHAR.
# Portas: Vite 1450, CDP 9250. Se alguma estiver ocupada, para sem mexer em nada.
set -u
NAME="${1:?uso: painel-rodar.sh decisoes|agora [sem-acao]}"
case "$NAME" in decisoes|agora) ;; *) echo "roteiro desconhecido: $NAME"; exit 2 ;; esac
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
. "$ROOT/e2e/limpeza-comum.sh"
IDENTIFIER=com.vokia.desktop.e2e17
e2e_isolar "$IDENTIFIER"
OUT="$ROOT/e2e/evidencias-painel"
LOG="$OUT/rodar-$NAME.log"
VITE_PORT=1450
CDP_PORT=9250
TAURI_CONFIG="{\"identifier\":\"$IDENTIFIER\",\"build\":{\"beforeDevCommand\":\"npx vite --port $VITE_PORT --strictPort\",\"devUrl\":\"http://localhost:$VITE_PORT\"}}"
mkdir -p "$OUT"
: > "$LOG"

for port in "$VITE_PORT" "$CDP_PORT"; do
  if netstat -ano | grep -q ":$port .*LISTENING"; then
    echo "PORTA_OCUPADA $port" | tee -a "$LOG"
    exit 8
  fi
done

trap e2e_limpar EXIT
(cd e2e/fake-claude && rustc -O claude-shim.rs -o claude.exe) >> "$LOG" 2>&1 || { echo "BUILD_SHIM_FALHOU" >> "$LOG"; exit 1; }
export PATH="$ROOT/e2e/fake-claude:$PATH"
export FAKE_CLAUDE_DIR="$OUT/fake"
mkdir -p "$FAKE_CLAUDE_DIR"
[ "${2:-}" = "sem-acao" ] && export E2E_SEM_ACAO=1

WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$CDP_PORT" \
  npx tauri dev --config src-tauri/tauri.dev.conf.json --config "$TAURI_CONFIG" > "$OUT/tauri-$NAME.log" 2>&1 &
APP_PID=$!
for _ in $(seq 1 200); do
  curl -s -m 2 "http://127.0.0.1:$CDP_PORT/json/list" | grep -q "localhost:$VITE_PORT" && break
  sleep 3
done

UPPER=$(echo "$NAME" | tr a-z A-Z)
export "${UPPER}_CDP_PORT=$CDP_PORT" "${UPPER}_APP_URL=http://localhost:$VITE_PORT"
node "e2e/$NAME.cdp.mjs" 2>&1 | tee -a "$LOG"
STATUS=${PIPESTATUS[0]}

taskkill //PID "$(cat /proc/$APP_PID/winpid)" //T //F >> "$LOG" 2>&1
echo "EXIT $STATUS"
exit "$STATUS"
