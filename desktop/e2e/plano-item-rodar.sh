#!/bin/bash
# Roteiro da Etapa 25 (plano do item). Uso a partir de desktop/: bash e2e/plano-item-rodar.sh
# App Tauri com o CLI falso, identificador isolado e portas Vite 1433 / CDP 9235.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=plano-item E2E_SCRIPT=plano-item.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e25
export VITE_PORT="${PLANO_VITE_PORT:-1433}" CDP_PORT="${PLANO_CDP_PORT:-9235}"
export PHASES=unica
exec bash e2e/fases-rodar.sh
