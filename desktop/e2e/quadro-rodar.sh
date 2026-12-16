#!/bin/bash
# Página Quadro de tarefas com cards semeados. Uso a partir de desktop/: bash e2e/quadro-rodar.sh
# App Tauri real; fase única "quadro". Portas: Vite 1616, CDP 9616. Resultado: e2e/RESULTADO-quadro.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=quadro E2E_SCRIPT=quadro.cdp.mjs IDENTIFIER=com.vokia.desktop.e2equadro
export VITE_PORT=1616 CDP_PORT=9616 PHASES="quadro"
exec bash e2e/fases-rodar.sh
