#!/bin/bash
# Driver genérico dos E2E em fases (persistencia, configuracoes). Não é chamado direto: veja persistencia-rodar.sh e configuracoes-rodar.sh.
# Variáveis exigidas: E2E_NAME, E2E_SCRIPT, IDENTIFIER, VITE_PORT, CDP_PORT, PHASES.
# Opcionais: E2E_BUILD_CMD (compila um shim extra), E2E_EXTRA_PATH (pasta do shim, no PATH do app) e
# E2E_NO_PROGRAM + E2E_NO_PROGRAM_PHASE (nessa fase o app sobe sem o programa no PATH, para simular "ausente").
# E2E_NO_PROGRAMS="fase=programa fase2=programa2" faz o mesmo para várias fases.
# App com o CLI falso e identificador isolado (outro app_data_dir e outro mutex do single-instance).
# Cada fase abre o app, roda o roteiro por CDP e encerra só a árvore do próprio app. Se uma porta estiver ocupada, para sem mexer em nada.
set -u
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
. "$ROOT/e2e/limpeza-comum.sh"
e2e_isolar "$IDENTIFIER"
OUT="$ROOT/e2e/evidencias-$E2E_NAME"
LOG="$OUT/rodar.log"
export E2E_FROZEN_UI=1
TAURI_CONFIG="{\"identifier\":\"$IDENTIFIER\",\"build\":{\"beforeDevCommand\":\"npx vite --port $VITE_PORT --strictPort\",\"devUrl\":\"http://localhost:$VITE_PORT\"}}"
# E2E_EMIT_EVENTS=1: concede ao WebView a permissão de emitir eventos (só nesta execução), para o roteiro injetar eventos pelo canal do Tauri.
if [ "${E2E_EMIT_EVENTS:-}" = "1" ]; then
  TAURI_CONFIG="{\"identifier\":\"$IDENTIFIER\",\"build\":{\"beforeDevCommand\":\"npx vite --port $VITE_PORT --strictPort\",\"devUrl\":\"http://localhost:$VITE_PORT\"},\"app\":{\"security\":{\"capabilities\":[\"default\",{\"identifier\":\"e2e-emit\",\"windows\":[\"main\"],\"permissions\":[\"core:event:allow-emit\"]}]}}}"
fi
mkdir -p "$OUT"
: > "$LOG"
rm -f "$OUT/checks.jsonl"

for port in "$VITE_PORT" "$CDP_PORT"; do
  if netstat -ano | grep -q ":$port .*LISTENING"; then
    echo "PORTA_OCUPADA $port" | tee -a "$LOG"
    exit 8
  fi
done

(cd e2e/fake-claude && rustc -O claude-shim.rs -o claude.exe) >> "$LOG" 2>&1 || { echo "BUILD_SHIM_FALHOU" >> "$LOG"; exit 1; }
if [ -n "${E2E_BUILD_CMD:-}" ]; then
  eval "$E2E_BUILD_CMD" >> "$LOG" 2>&1 || { echo "BUILD_EXTRA_FALHOU" >> "$LOG"; exit 1; }
fi
export PATH="$ROOT/e2e/fake-claude:${E2E_EXTRA_PATH:+$E2E_EXTRA_PATH:}$PATH"

path_without() {
  local kept="" dir
  local IFS=:
  for dir in $PATH; do
    [ -e "$dir/$1.exe" ] || [ -e "$dir/$1" ] || kept="${kept:+$kept:}$dir"
  done
  echo "$kept"
}
export FAKE_CLAUDE_DIR="$OUT/fake"
mkdir -p "$FAKE_CLAUDE_DIR"
export PERSIST_CDP_PORT="$CDP_PORT" PERSIST_APP_URL="http://localhost:$VITE_PORT" PERSIST_OUT_DIR="$OUT"
export PERSIST_DATA_DIR="${APPDATA}/${IDENTIFIER}"

restore_acl() { node e2e/$E2E_SCRIPT restore x >> "$LOG" 2>&1; }
trap 'restore_acl; e2e_limpar' EXIT

start_app() {
  local app_path="$PATH"
  if [ "$1" = "${E2E_NO_PROGRAM_PHASE:-}" ]; then app_path="$(path_without "$E2E_NO_PROGRAM")"; fi
  local pair
  for pair in ${E2E_NO_PROGRAMS:-}; do
    if [ "${pair%%=*}" = "$1" ]; then app_path="$(PATH="$app_path" path_without "${pair#*=}")"; fi
  done
  # E2E_FAKE_HOME_PHASE: nessa fase o app vê um HOME vazio e sem credenciais por variável, então os provedores aparecem "sem login".
  local home_env=(env)
  if [ "$1" = "${E2E_FAKE_HOME_PHASE:-}" ]; then
    rm -rf "$OUT/home-$1"; mkdir -p "$OUT/home-$1"
    export PERSIST_FAKE_HOME="$(cygpath -m "$OUT/home-$1")"
    home_env=(env -u ANTHROPIC_API_KEY -u CLAUDE_CODE_OAUTH_TOKEN -u OPENAI_API_KEY -u CODEX_API_KEY "HOME=$PERSIST_FAKE_HOME")
  fi
  PATH="$app_path" WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$CDP_PORT" \
    "${home_env[@]}" npx tauri dev ${E2E_TAURI_FLAGS:-} --config src-tauri/tauri.dev.conf.json --config "$TAURI_CONFIG" > "$OUT/tauri-$1.log" 2>&1 &
  APP_PID=$!
  echo "APP_START $1 $(date +%T)" >> "$LOG"
  APP_UP=0
  for _ in $(seq 1 240); do
    curl -s -m 2 "http://127.0.0.1:$CDP_PORT/json/list" | grep -q "localhost:$VITE_PORT" && { APP_UP=1; break; }
    # Build do app falhou (ex.: Rust sem compilar): não adianta esperar a porta do CDP.
    grep -qE "could not compile|error\[E[0-9]+\]" "$OUT/tauri-$1.log" 2>/dev/null && { echo "APP_BUILD_FALHOU $1" >> "$LOG"; break; }
    sleep 3
  done
  echo "CDP_UP $1 $APP_UP $(date +%T)" >> "$LOG"
}

stop_app() {
  taskkill //PID "$(cat /proc/$APP_PID/winpid)" //T //F >> "$LOG" 2>&1
  for _ in $(seq 1 30); do
    netstat -ano | grep -q ":$CDP_PORT .*LISTENING" || break
    sleep 1
  done
  sleep 2
  echo "APP_STOP $1 $(date +%T)" >> "$LOG"
}

for phase in $PHASES; do
  node e2e/$E2E_SCRIPT pre "$phase" >> "$LOG" 2>&1 || echo "PRE_FALHOU $phase" >> "$LOG"
  start_app "$phase"
  node e2e/$E2E_SCRIPT run "$phase" >> "$LOG" 2>&1
  echo "RUN_DONE $phase exit=$? $(date +%T)" >> "$LOG"
  stop_app "$phase"
  node e2e/$E2E_SCRIPT post "$phase" >> "$LOG" 2>&1 || true
  echo "POST_DONE $phase $(date +%T)" >> "$LOG"
done

node e2e/$E2E_SCRIPT report x >> "$LOG" 2>&1
echo "CHAIN_EXIT $? $(date +%T)" >> "$LOG"
