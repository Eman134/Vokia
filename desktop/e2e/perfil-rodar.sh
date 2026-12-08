#!/bin/bash
# E2E UP-4 (onboarding com nome e foto). Uso a partir de desktop/: bash e2e/perfil-rodar.sh [sufixo-do-controle-negativo]
# Com sufixo, a saída vai para evidencias-perfil-<sufixo> e o relatório não sobrescreve RESULTADO-onboarding.md. Portas: Vite 1485, CDP 9285.
# Fases: perfil (banco novo, fluxo completo), legado-texto e legado-forma (user_avatar gravado antes, ilegível ou com forma que não existe).
cd "$(dirname "$0")/.." || exit 9
SUFFIX="${1:-}"
export E2E_NAME="perfil${SUFFIX:+-$SUFFIX}" E2E_SCRIPT=perfil.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eperfil
export E2E_RESULT="${SUFFIX:+e2e/evidencias-$E2E_NAME/RESULTADO.md}"
export VITE_PORT=1485 CDP_PORT=9285 PHASES="${PERFIL_PHASES:-perfil legado-texto legado-forma}"
exec bash e2e/fases-rodar.sh
