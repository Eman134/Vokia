import { t } from '../../i18n'

export const ACTIVITY_COPY = {
  get title() { return t('teammap.title') },
  get projects() { return t('nav.projects') },
  copies: (count: number): string => t('teammap.copies', { count }),
} as const
