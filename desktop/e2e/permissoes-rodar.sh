#!/bin/bash
# Roteiro da Etapa 53. Uso a partir de desktop/: bash e2e/permissoes-rodar.sh [fake|real|todos]
# fake: CLI falso (flags por nível, --resume, ProjectBusy, persistência, migração, linha adulterada).
# real: claude real via shim de passagem, projeto git descartável (critérios 2, 3, 4 e 7).
# Portas: Vite 1431, CDP 9231. A fase real grava e2e/RESULTADO-permissoes-real.md e o anexa a e2e/RESULTADO-permissoes.md.
MODE="${1:-todos}"
cd "$(dirname "$0")/.." || exit 9
export VITE_PORT=1431 CDP_PORT=9231 IDENTIFIER=com.vokia.desktop.e2e53 E2E_SCRIPT=permissoes.cdp.mjs
status=0
if [ "$MODE" != real ]; then
  E2E_NAME=permissoes PHASES="fake persist-a persist-b migra-a migra-b tamper-b" bash e2e/fases-rodar.sh || status=$?
fi
if [ "$MODE" != fake ]; then
  export PERMISSOES_REAL=1 FAKE_CLAUDE_REAL="${FAKE_CLAUDE_REAL_PATH:-C:/Users/Kayke/.local/bin/claude.exe}"
  E2E_NAME=permissoes-real PHASES="real" bash e2e/fases-rodar.sh || status=$?
  if [ "$MODE" = todos ] && [ -f e2e/RESULTADO-permissoes.md ]; then
    { echo; echo "## Anexo · CLI real"; tail -n +2 e2e/RESULTADO-permissoes-real.md; } >> e2e/RESULTADO-permissoes.md
  fi
fi
exit "$status"
