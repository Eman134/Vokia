#!/bin/bash
# Re-teste do ciclo 3 dos anexos com CLI falsa. Uso a partir de desktop/: bash e2e/anexos-ciclo3-rodar.sh
# falha-cli: a CLI falha depois da mensagem gravada; reabrir: o app sobe de novo e o anexo enviado tem que continuar. Portas: Vite 1505, CDP 9305.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=anexos-ciclo3 E2E_SCRIPT=anexos-ciclo3.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eanexosciclo3
export VITE_PORT=1505 CDP_PORT=9305 PHASES="${PHASES:-falha-cli reabrir}"
exec bash e2e/fases-rodar.sh
