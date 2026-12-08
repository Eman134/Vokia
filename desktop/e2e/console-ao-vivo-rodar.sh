#!/bin/bash
# E2E do console ao vivo do agente (CV-8). Uso a partir de desktop/: bash e2e/console-ao-vivo-rodar.sh fake
# Reexecutar só alguns cenários: CONSOLE_SCENARIOS="3 7 16" bash e2e/console-ao-vivo-rodar.sh fake
# Portas: Vite 1497, CDP 9297.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=console-ao-vivo E2E_SCRIPT=console-ao-vivo.cdp.mjs IDENTIFIER=com.vokia.desktop.e2econ
# Credenciais de API de mentira no ambiente do app: o cenário 21 confere que a CLI não recebe a chave e que token OAuth e rota continuam.
export ANTHROPIC_API_KEY=sk-e2e-fake-nao-usar ANTHROPIC_AUTH_TOKEN=auth-e2e-fake-nao-usar CLAUDE_CODE_OAUTH_TOKEN=oauth-e2e-fake-nao-usar ANTHROPIC_BASE_URL=http://127.0.0.1:9/e2e-fake
export VITE_PORT=1497 CDP_PORT=9297 PHASES="fake"
exec bash e2e/fases-rodar.sh
