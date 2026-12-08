#!/bin/bash
# Etapa AV-4 (escolher e criar perfil de avatar). Uso a partir de desktop/: bash e2e/avatares-av4-rodar.sh
# Backend real (o db.rs aceita avatar_profiles). Com AV4_SIMULA_BACKEND=1 as fases usam configurações simuladas só para a chave (diagnóstico de front).
# Identificador isolado; o app reinicia entre as fases. Portas: Vite 1496, CDP 9296. Evidências: e2e/evidencias-av4.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=av4 E2E_SCRIPT=avatares-av4.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eav4 VITE_PORT=1496 CDP_PORT=9296
export PHASES="${PHASES:-backend-real criar reinicio invalidas invalida-reinicio leitura-invalida falha-gravacao}"
exec bash e2e/fases-rodar.sh
