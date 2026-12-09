#!/bin/bash
# Etapa 50B. Uso a partir de desktop/: bash e2e/time-dinamico-app.sh start|stop
# App Tauri real com o CLI falso e identificador isolado, nas portas padrão das suítes (Vite 1420, CDP 9222).
set -u
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
OUT="$ROOT/e2e/evidencias-50b"
PIDFILE="$OUT/app.pid"
IDENTIFIER=com.vokia.desktop.e2e50b
. "$ROOT/e2e/limpeza-comum.sh"
e2e_isolar "$IDENTIFIER"
mkdir -p "$OUT"
case "${1:?uso: start|stop}" in
  start)
    for port in 1420 9222; do
      if netstat -ano | grep -q ":$port .*LISTENING"; then echo "PORTA_OCUPADA $port"; exit 8; fi
    done
    (cd e2e/fake-claude && rustc -O claude-shim.rs -o claude.exe) > "$OUT/shim.log" 2>&1 || { echo BUILD_SHIM_FALHOU; exit 1; }
    export PATH="$ROOT/e2e/fake-claude:$PATH" FAKE_CLAUDE_DIR="$OUT/fake"
    mkdir -p "$FAKE_CLAUDE_DIR"
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222" \
      npx tauri dev --config src-tauri/tauri.dev.conf.json --config "{\"identifier\":\"$IDENTIFIER\"}" > "$OUT/tauri.log" 2>&1 &
    echo $! > "$PIDFILE"
    for _ in $(seq 1 240); do
      curl -s -m 2 http://127.0.0.1:9222/json/list | grep -q 'localhost:1420' && { echo CDP_UP; exit 0; }
      sleep 3
    done
    echo CDP_TIMEOUT; exit 1 ;;
  stop)
    taskkill //PID "$(cat /proc/$(cat "$PIDFILE")/winpid)" //T //F
    # O binário do app segue travado por instantes depois do taskkill; o cargo clean falharia nele.
    sleep 2
    e2e_limpar ;;
esac
