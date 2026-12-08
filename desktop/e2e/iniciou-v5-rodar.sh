#!/bin/bash
# Conferência do "Iniciou tarefa" sem visitar o Backlog, em dois projetos. Uso a partir de desktop/: bash e2e/iniciou-v5-rodar.sh
# Portas: Vite 1490, CDP 9290. Capturas em e2e/evidencias-visual/*-v5.png
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=iniciou-v5 E2E_SCRIPT=iniciou-v5.cdp.mjs IDENTIFIER=com.vokia.desktop.e2einiciouv5
export VITE_PORT=1490 CDP_PORT=9290 PHASES="fake"
exec bash e2e/fases-rodar.sh
