#!/bin/bash
# Roteiro da Etapa 6B (configurações no SQLite). Uso a partir de desktop/: bash e2e/configuracoes-rodar.sh
# Portas: Vite 1432, CDP 9234.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=configuracoes E2E_SCRIPT=configuracoes.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e6b
export VITE_PORT="${CONFIG_VITE_PORT:-1432}" CDP_PORT="${CONFIG_CDP_PORT:-9234}"
export PHASES="${CONFIG_PHASES:-fresh reabrir-escuro reabrir-claro reabrir-sistema banco-v1 valor-invalido corrompido somente-leitura invoke-direto}"
exec bash e2e/fases-rodar.sh
