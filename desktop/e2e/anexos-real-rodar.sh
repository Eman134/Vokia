#!/bin/bash
# Roteiro B dos anexos com o Claude real (custo da assinatura). Uso a partir de desktop/: bash e2e/anexos-real-rodar.sh
# O CLI falso só repassa ao claude real (FAKE_CLAUDE_REAL) e guarda uma cópia do stream. Portas: Vite 1503, CDP 9303.
cd "$(dirname "$0")/.." || exit 9
REAL="$(which claude)" || { echo "claude não encontrado"; exit 2; }
export FAKE_CLAUDE_REAL="$(cygpath -w "$REAL")"
export E2E_NAME=anexos-real E2E_SCRIPT=anexos-real.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eanexosreal
export VITE_PORT=1503 CDP_PORT=9303 PHASES="real"
exec bash e2e/fases-rodar.sh
