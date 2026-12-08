#!/bin/bash
# Responsividade do trilho que empurra o conteúdo, em todas as telas do trilho. Uso a partir de desktop/: bash e2e/trilho-responsivo-rodar.sh
# Só mede e reporta (relatório em e2e/evidencias-trilho-responsivo/RESULTADO.md). Portas: Vite 1485, CDP 9285. Compila em outra pasta de destino para não colidir com o vokia.exe de outro E2E em execução.
cd "$(dirname "$0")/.." || exit 9
# Com o argumento "ampliada": tema claro e escuro, alturas 700 e 900 e dados em volume (projetos, backlog e mensagens); saída em outra pasta.
SUFFIX="${1:-}"
if [ "$SUFFIX" = ampliada ]; then export RESP_THEMES=light,dark RESP_HEIGHTS=700,900 RESP_SEED=1; fi
export E2E_NAME="trilho-responsivo${SUFFIX:+-$SUFFIX}" E2E_SCRIPT=trilho-responsivo.cdp.mjs IDENTIFIER=com.vokia.desktop.e2etrilhoresp
export E2E_RESULT="e2e/evidencias-$E2E_NAME/RESULTADO.md"
export VITE_PORT=1485 CDP_PORT=9285 PHASES="fake"
export CARGO_TARGET_DIR="${TEMP:-/tmp}/vokia-target-responsivo"
exec bash e2e/fases-rodar.sh
