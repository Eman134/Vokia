#!/bin/bash
# E2E do catálogo de estados na sidebar, na conversa e na barra. Uso a partir de desktop/: bash e2e/estado-visual-rodar.sh
# Portas: Vite 1758, CDP 9758. Resultado: e2e/RESULTADO-estado-visual.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=estado-visual E2E_SCRIPT=estado-visual.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eestadovisual
export VITE_PORT=1758 CDP_PORT=9758 E2E_EMIT_EVENTS=1
exec bash e2e/frontend-visual-rodar-comum.sh
