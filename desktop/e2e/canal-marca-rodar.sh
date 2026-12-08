#!/bin/bash
# Etapa MC-2 (marca de canal no backend). Uso a partir de desktop/: bash e2e/canal-marca-rodar.sh
# Portas: Vite 1434, CDP 9234. Resultado: e2e/RESULTADO-canal-marca.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=canal-marca E2E_SCRIPT=canal-marca.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-mc2
export VITE_PORT=1434 CDP_PORT=9234 PHASES="marca"
exec bash e2e/fases-rodar.sh
