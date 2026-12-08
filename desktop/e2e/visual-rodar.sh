#!/bin/bash
# Capturas de tela do app real (trilho, onboarding, conversa) com o CLI falso. Uso a partir de desktop/: bash e2e/visual-rodar.sh
# Portas: Vite 1488, CDP 9288. Saída: e2e/evidencias-visual/*.png
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=visual E2E_SCRIPT=visual.cdp.mjs IDENTIFIER=com.vokia.desktop.e2evisual
export VITE_PORT=1488 CDP_PORT=9288 PHASES="fake"
exec bash e2e/fases-rodar.sh
