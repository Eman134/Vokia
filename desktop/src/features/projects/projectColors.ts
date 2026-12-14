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

const HEX_COLOR_RE = /^#[0-9a-fA-F]{6}$/

export function isHexColor(key: string): boolean {
  return HEX_COLOR_RE.test(key)
}

export function isProjectColorKey(key: string): key is ProjectColorKey {
  return key in PROJECT_COLORS
}

export function resolveProjectColor(key: string): string {
  if (isProjectColorKey(key) || isHexColor(key)) return key
  return DEFAULT_PROJECT_COLOR
}

export function projectColorCss(color: string): string {
  const resolved = resolveProjectColor(color)
  return isHexColor(resolved) ? resolved : `var(--color-project-${resolved})`
}

// Sem escolha gravada, a cor sai do id: o mesmo projeto tem sempre a mesma cor.
export function projectColorOf(project: { id: number; color: string | null }): string {
  if (project.color !== null && (isProjectColorKey(project.color) || isHexColor(project.color))) {
    return project.color
  }
  return PROJECT_COLOR_KEYS[project.id % PROJECT_COLOR_KEYS.length]
}
