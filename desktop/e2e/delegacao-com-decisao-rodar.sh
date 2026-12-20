#!/bin/bash
# E2E: delegação e decisão na mesma resposta valem as duas. Uso a partir de desktop/: bash e2e/delegacao-com-decisao-rodar.sh
# Portas: Vite 1581, CDP 9381. Resultado: e2e/RESULTADO-delegacao-com-decisao.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=delegacao-com-decisao E2E_SCRIPT=delegacao-com-decisao.cdp.mjs IDENTIFIER=com.vokia.desktop.e2edecdeleg
export E2E_TAURI_FLAGS=--no-watch
export VITE_PORT=1581 CDP_PORT=9381 PHASES="mapa"
exec bash e2e/fases-rodar.sh
