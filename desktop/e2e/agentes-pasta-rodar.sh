#!/bin/bash
# Roteiro da Etapa 52. Uso a partir de desktop/: bash e2e/agentes-pasta-rodar.sh fake|real
# fake: CLI falso (critérios 3 backend, 4 e 5). real: claude real via shim de passagem, em projeto git descartável (critérios 1, 2, 6 e 7).
# Portas: Vite 1421, CDP 9223.
MODE="${1:?uso: agentes-pasta-rodar.sh fake|real}"
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=agentes-pasta E2E_SCRIPT=agentes-pasta.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e52
export VITE_PORT=1421 CDP_PORT=9223 PHASES="$MODE"
[ "$MODE" = real ] && export FAKE_CLAUDE_REAL="${FAKE_CLAUDE_REAL_PATH:-C:/Users/Kayke/.local/bin/claude.exe}"
exec bash e2e/fases-rodar.sh
