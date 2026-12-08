#!/bin/bash
# Etapa 10 (validação visual das telas, claro e escuro). Uso a partir de desktop/: bash e2e/ui-telas-rodar.sh
# App Tauri real com o CLI falso e identificador isolado. Portas: Vite 1493, CDP 9293.
# Saída: e2e/evidencias-ui/*.png, achados-ui.json e RESULTADO-ui.md. Sai com 1 se algum check falhar.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=ui E2E_SCRIPT=ui-telas.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eui
export VITE_PORT=1493 CDP_PORT=9293 PHASES="fake"
bash e2e/fases-rodar.sh
status=$?
[ "$status" -ne 0 ] && exit "$status"
grep -q '"passed":false' e2e/evidencias-ui/checks.jsonl && exit 1
exit 0
