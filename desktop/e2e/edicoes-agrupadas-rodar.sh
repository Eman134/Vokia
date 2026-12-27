#!/bin/bash
# E2E das edições agrupadas e do diff no hover. Uso a partir de desktop/: bash e2e/edicoes-agrupadas-rodar.sh
# Portas: Vite 1690, CDP 9690. Resultado: e2e/RESULTADO-edicoes-agrupadas.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=edicoes-agrupadas E2E_SCRIPT=edicoes-agrupadas.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eedicoesagrupadas
export VITE_PORT=1690 CDP_PORT=9690 E2E_EMIT_EVENTS=1
exec bash e2e/frontend-visual-rodar-comum.sh
