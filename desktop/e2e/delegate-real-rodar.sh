#!/bin/bash
# Rodada REAL do delegate e das tools corrigidas (Claude de verdade, pela assinatura; custo da franquia). Uso a partir de desktop/: bash e2e/delegate-real-rodar.sh
# O CLI falso só repassa ao claude real (FAKE_CLAUDE_REAL) e guarda uma cópia do stream. Portas: Vite 1613, CDP 9613.
cd "$(dirname "$0")/.." || exit 9
REAL="$(which claude)" || { echo "claude não encontrado"; exit 2; }
export FAKE_CLAUDE_REAL="$(cygpath -w "$REAL")"
export E2E_NAME=delegate-real E2E_SCRIPT=delegate-real.cdp.mjs IDENTIFIER=com.vokia.desktop.e2edelegatereal
export VITE_PORT=1613 CDP_PORT=9613 PHASES="real"
# Target próprio: o tauri dev do usuário trava src-tauri/target/debug/vokia.exe e o build do E2E falharia ao substituí-lo.
export CARGO_TARGET_DIR="${LOCALAPPDATA}/vokia-e2e-target"
exec bash e2e/fases-rodar.sh
