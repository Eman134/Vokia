#!/bin/bash
# Roteiro da Etapa 11 (Páginas Projetos e Novo projeto). Uso a partir de desktop/: bash e2e/projetos-rodar.sh
# Portas: Vite 1451, CDP 9253 (mude com PROJETOS_VITE_PORT e PROJETOS_CDP_PORT). Usa o gh falso de e2e/fake-gh; as fases sem-gh e sem-git sobem o app sem esse programa no PATH.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=projetos E2E_SCRIPT=projetos.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e11
export VITE_PORT="${PROJETOS_VITE_PORT:-1451}" CDP_PORT="${PROJETOS_CDP_PORT:-9253}"
export PHASES="${PROJETOS_PHASES:-principal reabrir sem-gh sem-git}"
export E2E_BUILD_CMD='(cd e2e/fake-gh && rustc -O gh-shim.rs -o gh.exe)'
export E2E_EXTRA_PATH="$PWD/e2e/fake-gh"
export E2E_NO_PROGRAMS="sem-gh=gh sem-git=git"
export GH_SHIM_DIR="$PWD/e2e/evidencias-projetos/gh"
mkdir -p "$GH_SHIM_DIR"
exec bash e2e/fases-rodar.sh
