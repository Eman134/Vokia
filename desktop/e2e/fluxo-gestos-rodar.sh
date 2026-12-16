#!/bin/bash
# E2E dos gestos do canvas do fluxo (arrastar, quadrado, zoom, pan, curva, idioma). Uso a partir de desktop/: bash e2e/fluxo-gestos-rodar.sh
# Portas: Vite 1617, CDP 9617. Resultado: e2e/RESULTADO-fluxo-gestos.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=fluxo-gestos E2E_SCRIPT=fluxo-gestos.cdp.mjs IDENTIFIER=com.vokia.desktop.e2efluxogestos
export VITE_PORT=1617 CDP_PORT=9617
exec bash e2e/frontend-visual-rodar-comum.sh
