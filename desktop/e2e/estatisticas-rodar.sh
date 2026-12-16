#!/bin/bash
# Página Estatísticas com uso semeado. Uso a partir de desktop/: bash e2e/estatisticas-rodar.sh
# App Tauri real; fase única "graficos". Portas: Vite 1615, CDP 9615. Resultado: e2e/RESULTADO-estatisticas.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=estatisticas E2E_SCRIPT=estatisticas.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eestat
export VITE_PORT=1615 CDP_PORT=9615 PHASES="graficos"
exec bash e2e/fases-rodar.sh
