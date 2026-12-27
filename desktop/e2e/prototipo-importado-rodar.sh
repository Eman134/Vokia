#!/bin/bash
# E2E do protótipo importado. Uso a partir de desktop/: [E2E_USER_ZIP=<zip>] bash e2e/prototipo-importado-rodar.sh
# Precisa da build empacotada (`tauri build --debug`): só nela o CSP do app vale. CDP 9691. Resultado: e2e/RESULTADO-prototipo-importado.md.
set -u
cd "$(dirname "$0")/.." || exit 9
IDENTIFIER=com.vokia.desktop.e2eprototipoimportado
CDP_PORT=9691
OUT="$PWD/e2e/evidencias-prototipo-importado"
mkdir -p "$OUT"
rm -f "$OUT"/*.png "$OUT"/*.zip "$OUT/checks.jsonl"

. "$PWD/e2e/limpeza-comum.sh"
if netstat -ano | grep -q ":$CDP_PORT .*LISTENING"; then echo "PORTA_OCUPADA $CDP_PORT"; exit 8; fi
e2e_isolar "$IDENTIFIER"
case "$APPDATA/$IDENTIFIER" in *"$IDENTIFIER") rm -rf "$APPDATA/$IDENTIFIER" "$LOCALAPPDATA/$IDENTIFIER" ;; esac

npx tauri build --debug --no-bundle --config "{\"identifier\":\"$IDENTIFIER\"}" > "$OUT/tauri.log" 2>&1 || { echo APP_BUILD_FALHOU; tail -30 "$OUT/tauri.log"; e2e_limpar; exit 9; }

WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$CDP_PORT" "$CARGO_TARGET_DIR/debug/vokia.exe" > "$OUT/app.log" 2>&1 &
APP_PID=$!
trap 'taskkill //PID "$(cat /proc/$APP_PID/winpid)" //T //F > /dev/null 2>&1; e2e_limpar' EXIT

for _ in $(seq 1 100); do
  curl -s -m 2 "http://127.0.0.1:$CDP_PORT/json/list" | grep -q "tauri.localhost" && break
  sleep 1
done

export CDP_PORT APP_URL="http://tauri.localhost" OUT_DIR="$(cygpath -m "$OUT")"
node e2e/prototipo-importado.cdp.mjs | tee "$OUT/run.log"
exit "${PIPESTATUS[0]}"
