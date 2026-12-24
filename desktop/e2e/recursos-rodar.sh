#!/bin/bash
# Uso de CPU e memória do app, saída dos terminais em lotes, builds em paralelo e hibernação. Uso a partir de desktop/: bash e2e/recursos-rodar.sh
# App Tauri real, identificador isolado e CLI falso: não gasta franquia. Só Windows. Portas: Vite 1573, CDP 9373.
# A fase hibernar espera o prazo mínimo real e leva 16 min: PHASES=hibernar bash e2e/recursos-rodar.sh
# Comparar versões: rode o mesmo roteiro num checkout de cada uma e confronte os evidencias-recursos/medidas.json.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=recursos E2E_SCRIPT=recursos.cdp.mjs IDENTIFIER=com.vokia.desktop.e2erecursos
export VITE_PORT="${RECURSOS_VITE_PORT:-1573}" CDP_PORT="${RECURSOS_CDP_PORT:-9373}" PHASES="${PHASES:-uso compilar}"
export CLAUDE_CONFIG_DIR="$(cygpath -m "$PWD/e2e/evidencias-recursos/claude-config")"
exec bash e2e/fases-rodar.sh
