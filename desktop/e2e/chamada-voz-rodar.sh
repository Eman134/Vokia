#!/bin/bash
# E2E da chamada de voz fora do protótipo. Uso a partir de desktop/: bash e2e/chamada-voz-rodar.sh
# Requisitos do Whisper em chamada-rodar-comum.sh. Portas: Vite 1645, CDP 9645. Resultado: e2e/RESULTADO-chamada-voz.md.
export E2E_NAME=chamada-voz E2E_SCRIPT=chamada-voz.cdp.mjs IDENTIFIER=com.vokia.desktop.e2echamadavoz
export VITE_PORT=1645 CDP_PORT=9645
exec bash "$(dirname "$0")/chamada-rodar-comum.sh"
