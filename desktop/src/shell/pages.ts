import { defineAsyncComponent, type Component } from 'vue'
import type { AppPage } from './railNav'

// Cada página é um pedaço próprio do pacote: só ocupa memória depois de aberta.
export const PAGE_VIEWS: Partial<Record<AppPage, readonly Component[]>> = {
  inbox: [defineAsyncComponent(() => import('../features/inbox/InboxPage.vue'))],
  'work-hub': [defineAsyncComponent(() => import('../features/workHub/GlobalWorkPage.vue'))],
  agentes: [defineAsyncComponent(() => import('../features/agents/AgentesPage.vue'))],
  estatisticas: [defineAsyncComponent(() => import('../features/usage/EstatisticasPage.vue'))],
  skills: [defineAsyncComponent(() => import('../features/skills/SkillsPage.vue'))],
  canvas: [defineAsyncComponent(() => import('../features/artifacts/ArtefatosPage.vue'))],
  onboarding: [defineAsyncComponent(() => import('../features/onboarding/OnboardingPage.vue'))],
  memoria: [defineAsyncComponent(() => import('../features/memory/MemoriaPage.vue'))],
  'novo-projeto': [defineAsyncComponent(() => import('../features/projects/NovoProjetoPage.vue'))],
  backlog: [defineAsyncComponent(() => import('../features/backlog/TasksPage.vue'))],
  diff: [defineAsyncComponent(() => import('../features/diff/DiffPage.vue'))],
  mapa: [defineAsyncComponent(() => import('../features/teammap/MapaPage.vue'))],
}
