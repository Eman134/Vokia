#!/bin/bash
# E2E 5T dos canais. Uso a partir de desktop/: bash e2e/canais-rodar.sh
# Fase ui (cria, valida, exclui, troca de projeto) e fase reabre (o app fecha e abre com os mesmos dados).
# Portas: Vite 1435, CDP 9235. Resultado: e2e/RESULTADO-canais.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=canais E2E_SCRIPT=canais.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-5t
export VITE_PORT=1435 CDP_PORT=9235 PHASES="ui reabre"
exec bash e2e/fases-rodar.sh
