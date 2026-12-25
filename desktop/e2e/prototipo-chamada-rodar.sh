#!/bin/bash
# E2E da chamada de voz no protótipo. Uso a partir de desktop/: bash e2e/prototipo-chamada-rodar.sh
# Requisitos do Whisper em chamada-rodar-comum.sh. Portas: Vite 1643, CDP 9643. Resultado: e2e/RESULTADO-prototipo-chamada.md.
export E2E_NAME=prototipo-chamada E2E_SCRIPT=prototipo-chamada.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eprototipochamada
export VITE_PORT=1643 CDP_PORT=9643
exec bash "$(dirname "$0")/chamada-rodar-comum.sh"
