#!/bin/bash
# Conferência: "Iniciou tarefa" (move_card para In progress) e "Virar pedido" (propose_request), app real com CLI falso. Uso a partir de desktop/: bash e2e/tarefa-pedido-rodar.sh
# Portas: Vite 1489, CDP 9289. Capturas em e2e/evidencias-visual/*-v4.png
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=tarefa-pedido E2E_SCRIPT=tarefa-pedido.cdp.mjs IDENTIFIER=com.vokia.desktop.e2etarefa
export VITE_PORT=1489 CDP_PORT=9289 PHASES="fake"
exec bash e2e/fases-rodar.sh
