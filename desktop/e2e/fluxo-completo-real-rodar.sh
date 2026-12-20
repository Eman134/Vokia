#!/bin/bash
# Rodada REAL do fluxo completo (pedido ao Ember → card → triagem → plano → aceitar → implementar), Claude de verdade pela assinatura (custo da franquia).
# Uso a partir de desktop/: bash e2e/fluxo-completo-real-rodar.sh. Portas: Vite 1614, CDP 9614.
cd "$(dirname "$0")/.." || exit 9
REAL="$(which claude)" || { echo "claude não encontrado"; exit 2; }
export FAKE_CLAUDE_REAL="$(cygpath -w "$REAL")"
export E2E_NAME=fluxo-completo-real E2E_SCRIPT=fluxo-completo-real.cdp.mjs IDENTIFIER=com.vokia.desktop.e2efluxocompleto
export VITE_PORT=1614 CDP_PORT=9614 PHASES="real"
export CARGO_TARGET_DIR="${LOCALAPPDATA}/vokia-e2e-target"
exec bash e2e/fases-rodar.sh
