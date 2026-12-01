import type { RailPage } from '../../shell/railNav'
import { i18n } from '../../i18n'
import type { TeamStatus } from './status'

export const PAGE_PLACEHOLDER: Partial<Record<RailPage, (project: string) => string>> = {
  projetos: () => i18n.global.t('team.composer.placeholderProjects'),
  conversas: (project) => (project ? i18n.global.t('team.composer.placeholderChannel', { project }) : ''),
}

export const QUEUE_SUFFIX = '' // kept for compatibility; use queueSuffix()
export function queueSuffix(): string {
  return i18n.global.t('team.composer.queueSuffix')
}

export function placeholderFor(
  page: RailPage | null,
  project: string,
  status: TeamStatus,
  statusPlaceholder: string,
  screenText?: string,
): string {
  // Só o repouso usa o texto da página: erro e pausado precisam continuar visíveis.
  const pagePlaceholder = page === null || status !== 'rest' ? undefined : PAGE_PLACEHOLDER[page]
  return screenText && pagePlaceholder ? screenText : pagePlaceholder?.(project) || statusPlaceholder
}
