#!/bin/bash
# Re-teste pontual das correções dos anexos (ciclo 2). Uso a partir de desktop/: bash e2e/anexos-correcoes-rodar.sh
# cli-ausente roda sem o claude no PATH (falha do send_request antes da mensagem); limpar e composer usam a CLI falsa.
# Portas: Vite 1504, CDP 9304.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=anexos-correcoes E2E_SCRIPT=anexos-correcoes.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eanexoscorr
export VITE_PORT=1504 CDP_PORT=9304 PHASES="${PHASES:-cli-ausente limpar composer}" E2E_NO_PROGRAMS="cli-ausente=claude"
exec bash e2e/fases-rodar.sh
