#!/bin/bash
# E2E RL-2 do trilho em altura total. Uso a partir de desktop/: bash e2e/trilho-altura-rodar.sh [sufixo-do-controle-negativo]
# Com sufixo, a saída vai para evidencias-trilho-altura-<sufixo> e o relatório não sobrescreve RESULTADO-trilho.md. Portas: Vite 1483, CDP 9283.
cd "$(dirname "$0")/.." || exit 9
SUFFIX="${1:-}"
export E2E_NAME="trilho-altura${SUFFIX:+-$SUFFIX}" E2E_SCRIPT=trilho-altura.cdp.mjs IDENTIFIER=com.vokia.desktop.e2etrilhoaltura
export E2E_RESULT="${SUFFIX:+e2e/evidencias-$E2E_NAME/RESULTADO.md}"
export VITE_PORT=1483 CDP_PORT=9283 PHASES="fake"
exec bash e2e/fases-rodar.sh
