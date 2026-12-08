// Stub de teste (só no vite.balao.config.ts): ActionBar.vue ainda importa ACTIVE_PAGE, que railNav.ts não exporta mais
// no estado atual da árvore de trabalho. Reexporta tudo e fixa a página ativa em DEFAULT_PAGE (conversas).
import { DEFAULT_PAGE } from '../../src/shell/railNav'

export * from '../../src/shell/railNav'

export const ACTIVE_PAGE = DEFAULT_PAGE
