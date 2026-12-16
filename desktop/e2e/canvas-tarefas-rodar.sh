#!/bin/bash
# E2E do canvas de tarefas ao vivo (busca, terminais, conexões, zoom, arrasto, organizar, idioma). Uso a partir de desktop/: bash e2e/canvas-tarefas-rodar.sh
# Portas: Vite 1626, CDP 9626. Resultado: e2e/RESULTADO-canvas-tarefas.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=canvas-tarefas E2E_SCRIPT=canvas-tarefas.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ecanvastarefas
export VITE_PORT=1626 CDP_PORT=9626
exec bash e2e/frontend-visual-rodar-comum.sh
