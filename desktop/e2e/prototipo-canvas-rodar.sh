#!/bin/bash
# E2E do canvas de protótipo (ao vivo, cursor do agente, fluxo, comentários, camadas, inspeção, histórico). Uso a partir de desktop/: bash e2e/prototipo-canvas-rodar.sh
# Portas: Vite 1641, CDP 9641. Resultado: e2e/RESULTADO-prototipo-canvas.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=prototipo-canvas E2E_SCRIPT=prototipo-canvas.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eprototipocanvas
export VITE_PORT=1641 CDP_PORT=9641
exec bash e2e/frontend-visual-rodar-comum.sh
