import { t } from '../../i18n'

// As chaves casam com os tokens --color-project-* de styles/tokens.css e com PROJECT_COLORS de projects/manage.rs.
export const PROJECT_COLORS = {
  rose: { get label() { return t('projects.colors.rose') } },
  peach: { get label() { return t('projects.colors.peach') } },
  yellow: { get label() { return t('projects.colors.yellow') } },
  green: { get label() { return t('projects.colors.green') } },
  teal: { get label() { return t('projects.colors.teal') } },
  blue: { get label() { return t('projects.colors.blue') } },
  purple: { get label() { return t('projects.colors.purple') } },
  pink: { get label() { return t('projects.colors.pink') } },
  indigo: { get label() { return t('projects.colors.indigo') } },
  cyan: { get label() { return t('projects.colors.cyan') } },
  emerald: { get label() { return t('projects.colors.emerald') } },
  lime: { get label() { return t('projects.colors.lime') } },
  amber: { get label() { return t('projects.colors.amber') } },
  orange: { get label() { return t('projects.colors.orange') } },
  slate: { get label() { return t('projects.colors.slate') } },
  crimson: { get label() { return t('projects.colors.crimson') } },
} as const

export type ProjectColorKey = keyof typeof PROJECT_COLORS

export const PROJECT_COLOR_KEYS = Object.keys(PROJECT_COLORS) as ProjectColorKey[]
export const DEFAULT_PROJECT_COLOR: ProjectColorKey = PROJECT_COLOR_KEYS[0]

export function isProjectColorKey(key: string): key is ProjectColorKey {
  return key in PROJECT_COLORS
}

export function resolveProjectColor(key: string): ProjectColorKey {
  return isProjectColorKey(key) ? key : DEFAULT_PROJECT_COLOR
}

// Sem escolha gravada, a cor sai do id: o mesmo projeto tem sempre a mesma cor.
export function projectColorOf(project: { id: number; color: string | null }): ProjectColorKey {
  if (project.color !== null && isProjectColorKey(project.color)) return project.color
  return PROJECT_COLOR_KEYS[project.id % PROJECT_COLOR_KEYS.length]
}
