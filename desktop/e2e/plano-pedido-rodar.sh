#!/bin/bash
# Modal de pedido de plano (frase com lacunas e nota salva). Uso a partir de desktop/: bash e2e/plano-pedido-rodar.sh
# App Tauri com o CLI falso, identificador isolado e portas Vite 1433 / CDP 9236. Resultado: e2e/RESULTADO-plano-pedido.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=plano-pedido E2E_SCRIPT=plano-pedido.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-plano-pedido
export VITE_PORT="${PLANO_VITE_PORT:-1433}" CDP_PORT="${PLANO_CDP_PORT:-9236}"
export PHASES=unica
exec bash e2e/fases-rodar.sh
