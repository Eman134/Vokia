#!/bin/bash
# E2E da OG-15 (validação final). Uso a partir de desktop/: bash e2e/validacao-final-rodar.sh fake
# App Tauri real com o CLI falso e identificador isolado (fases-rodar.sh). Portas: Vite 1593, CDP 9393. Resultado: e2e/RESULTADO-validacao-final.md.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=validacao-final E2E_SCRIPT=validacao-final.cdp.mjs IDENTIFIER=com.vokia.desktop.e2evalfinal
export E2E_TAURI_FLAGS=--no-watch
export VITE_PORT=1593 CDP_PORT=9393 PHASES="fake"
exec bash e2e/fases-rodar.sh
