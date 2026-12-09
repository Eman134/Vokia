#!/bin/bash
# Roteiro da Etapa 6R-3. Uso a partir de desktop/: bash e2e/delegacao-rodar.sh fake|real
# fake: app com o CLI falso (e2e/fake-claude) e os cenários determinísticos.
# real: app com o CLI real em modo de passagem (o shim registra prompt, argv e diretório e repassa ao claude): 3 execuções de real (1 a 10, 1 a 20, três pedidos livres), real-misto e real-animais (teto de 30 turnos no shim).
# Usa só as portas 1421 (Vite) e 9223 (CDP); se alguma estiver ocupada, para sem mexer em nada. Encerra só a árvore do próprio app.
set -u
MODE="${1:?uso: delegacao-rodar.sh fake|real}"
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
. "$ROOT/e2e/limpeza-comum.sh"
IDENTIFIER=com.vokia.desktop.e2e6r3
e2e_isolar "$IDENTIFIER"
OUT="$ROOT/e2e/evidencias-cache-6r3"
LOG="$OUT/rodar-$MODE.log"
TAURI_CONFIG='{"identifier":"'"$IDENTIFIER"'","build":{"beforeDevCommand":"npx vite --port 1421 --strictPort","devUrl":"http://localhost:1421"}}'
REAL_CLI="${FAKE_CLAUDE_REAL_PATH:-C:/Users/Kayke/.local/bin/claude.exe}"
mkdir -p "$OUT"
: > "$LOG"

# Outra instância da Vokia (ex.: o `tauri dev` do usuário na 1420) não é tocada: o identificador de teste dá outro mutex ao single-instance e outro diretório de dados.
if tasklist | grep -qi "^vokia.exe"; then echo "VOKIA_DE_TERCEIROS_ABERTO (ignorado, identificador isolado)" >> "$LOG"; fi
for port in 1421 9223; do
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

if [ "$MODE" = fake ]; then
  SCENARIOS="${DELEGACAO_SCENARIOS:-contagem rejeicao tres-rejeicoes animais livre continuidade privada misto estagnacao objetivo delegacao delegacao-loop meio falha-cli interpretacao}"
else
  export FAKE_CLAUDE_REAL="$REAL_CLI"
  SCENARIOS="${DELEGACAO_SCENARIOS:-real real real real-misto real-animais}"
fi

WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9223" \
  npx tauri dev --config src-tauri/tauri.dev.conf.json --config "$TAURI_CONFIG" > "$OUT/tauri-$MODE.log" 2>&1 &
APP_PID=$!
echo "APP_START $MODE $(date +%T)" >> "$LOG"
for _ in $(seq 1 200); do
  curl -s -m 2 http://127.0.0.1:9223/json/list | grep -q 'localhost:1421' && break
  sleep 3
done
echo "CDP_UP $(date +%T)" >> "$LOG"

for scenario in $SCENARIOS; do
  node e2e/delegacao.cdp.mjs "$scenario" >> "$LOG" 2>&1
  echo "SCENARIO_DONE $scenario exit=$? $(date +%T)" >> "$LOG"
done

taskkill //PID "$(cat /proc/$APP_PID/winpid)" //T //F >> "$LOG" 2>&1
echo "CHAIN_EXIT $(date +%T)" >> "$LOG"
