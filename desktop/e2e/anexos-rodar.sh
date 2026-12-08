#!/bin/bash
# Roteiro A dos anexos com CLI falsa (sem custo de assinatura). Uso a partir de desktop/: bash e2e/anexos-rodar.sh
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=anexos E2E_SCRIPT=anexos.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eanexos
export VITE_PORT=1502 CDP_PORT=9302 PHASES="anexar reinicio"
exec bash e2e/fases-rodar.sh
