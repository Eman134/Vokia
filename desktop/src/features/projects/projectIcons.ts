import { t } from '../../i18n'

interface ProjectIconInfo {
  label: string
  path: string
}

// As chaves são gravadas em projects.symbol e validadas pela allowlist PROJECT_ICONS de projects.rs.
export const PROJECT_ICONS = {
  folder: { get label() { return t('projects.icons.folder') }, path: 'M2 4h4.5L8 5.5h6V13H2z' },
  circle: { get label() { return t('projects.icons.circle') }, path: 'M8 2.5a5.5 5.5 0 110 11 5.5 5.5 0 010-11z' },
  target: { get label() { return t('projects.icons.target') }, path: 'M8 2.5a5.5 5.5 0 110 11 5.5 5.5 0 010-11zM8 6a2 2 0 110 4 2 2 0 010-4z' },
  triangle: { get label() { return t('projects.icons.triangle') }, path: 'M8 2.5l5.5 10h-11z' },
  square: { get label() { return t('projects.icons.square') }, path: 'M3.5 3.5h9v9h-9z' },
  diamond: { get label() { return t('projects.icons.diamond') }, path: 'M8 2l6 6-6 6-6-6z' },
  document: { get label() { return t('projects.icons.document') }, path: 'M4 1.5h5.5l3 3v10H4zM9.5 1.5v3h3M6 8h4.5M6 10.5h4.5' },
  diagram: { get label() { return t('projects.icons.diagram') }, path: 'M3 2.5h4v3H3zM9 10.5h4v3H9zM5 5.5v2.5h6v2.5' },
  whiteboard: { get label() { return t('projects.icons.whiteboard') }, path: 'M2 2.5h5v4H2zM9.5 9.5a2.5 2.5 0 105 0 2.5 2.5 0 00-5 0zM2 13.5l3-4 3 4zM7 4.5h3.5v3' },
  star: { get label() { return t('projects.icons.star') }, path: 'M8 2.3L9.5 6.3L13.7 6.45L10.4 9.1L11.5 13.15L8 10.8L4.5 13.15L5.6 9.1L2.3 6.45L6.5 6.3Z' },
  heart: { get label() { return t('projects.icons.heart') }, path: 'M8 13.5C3 10 2.5 7.5 3.5 5.5C4.5 3.5 7.2 3.5 8 5.5C8.8 3.5 11.5 3.5 12.5 5.5C13.5 7.5 13 10 8 13.5Z' },
  bolt: { get label() { return t('projects.icons.bolt') }, path: 'M9 2.5L4.5 9H8L7 13.5L11.5 7H8Z' },
  flag: { get label() { return t('projects.icons.flag') }, path: 'M3.5 14V2.5M3.5 3H12L10.5 5.5L12 8H3.5' },
  bookmark: { get label() { return t('projects.icons.bookmark') }, path: 'M4.5 2.5H11.5V13.5L8 10.5L4.5 13.5Z' },
  hexagon: { get label() { return t('projects.icons.hexagon') }, path: 'M8 2.5L13 5.25V10.75L8 13.5L3 10.75V5.25Z' },
  cross: { get label() { return t('projects.icons.cross') }, path: 'M6 2.5H10V6H13.5V10H10V13.5H6V10H2.5V6H6Z' },
  moon: { get label() { return t('projects.icons.moon') }, path: 'M11 2.5A5.5 5.5 0 1 0 13.5 10.5A4.5 4.5 0 0 1 11 2.5Z' },
  cloud: { get label() { return t('projects.icons.cloud') }, path: 'M4.5 12.5H12A2.75 2.75 0 0 0 12 7A4 4 0 0 0 4.7 6.2A2.8 2.8 0 0 0 4.5 12.5Z' },
  leaf: { get label() { return t('projects.icons.leaf') }, path: 'M3 13C3 7 6.5 3 13 3C13 9.5 9.5 13 3 13ZM3 13L9 7' },
  bars: { get label() { return t('projects.icons.bars') }, path: 'M3 13.5H13.5M4.5 11V8M8 11V4.5M11.5 11V6.5' },
  lock: { get label() { return t('projects.icons.lock') }, path: 'M4.5 7H11.5V13.5H4.5ZM6 7V5A2 2 0 0 1 10 5V7' },
  bell: { get label() { return t('projects.icons.bell') }, path: 'M4 11.5V7A4 4 0 0 1 12 7V11.5L13 12.5H3ZM6.5 14H9.5' },
  mountain: { get label() { return t('projects.icons.mountain') }, path: 'M2 13L6 6L8.5 9.5L10 7.5L14 13Z' },
  sun: { get label() { return t('projects.icons.sun') }, path: 'M8 5.5A2.5 2.5 0 1 0 8 10.5A2.5 2.5 0 1 0 8 5.5ZM8 1.5V3M8 13V14.5M1.5 8H3M13 8H14.5M3.6 3.6L4.7 4.7M11.3 11.3L12.4 12.4M12.4 3.6L11.3 4.7M4.7 11.3L3.6 12.4' },
  code: { get label() { return t('projects.icons.code') }, path: 'M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5M9 3 7 13' },
  terminal: { get label() { return t('projects.icons.terminal') }, path: 'M2.5 3.5h11v9h-11zM4.5 6.5 7 8.5l-2.5 2M8 10.5h3' },
  gitBranch: { get label() { return t('projects.icons.gitBranch') }, path: 'M4.5 4.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3ZM11.5 6.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3ZM4.5 14.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3ZM4.5 4.5v7M11.5 6.5c0 2.5-7 1.5-7 5' },
  cpu: { get label() { return t('projects.icons.cpu') }, path: 'M4.5 4.5h7v7h-7zM6 2v2.5M10 2v2.5M6 11.5V14M10 11.5V14M2 6h2.5M2 10h2.5M11.5 6H14M11.5 10H14' },
  database: { get label() { return t('projects.icons.database') }, path: 'M3.5 4.5c0-1.1 2-2 4.5-2s4.5.9 4.5 2v7c0 1.1-2 2-4.5 2s-4.5-.9-4.5-2zM3.5 4.5c0 1.1 2 2 4.5 2s4.5-.9 4.5-2M3.5 8c0 1.1 2 2 4.5 2s4.5-.9 4.5-2' },
  globe: { get label() { return t('projects.icons.globe') }, path: 'M8 2a6 6 0 1 0 0 12A6 6 0 0 0 8 2ZM2.5 8h11M8 2c1.8 1.8 1.8 10.2 0 12M8 2c-1.8 1.8-1.8 10.2 0 12' },
  rocket: { get label() { return t('projects.icons.rocket') }, path: 'M8 2c2.5 1.5 4 4.5 4 8l-2 2H6L4 10c0-3.5 1.5-6.5 4-8ZM6.5 12 5 14.5M9.5 12 11 14.5M8 6.5a1 1 0 1 0 0 2 1 1 0 0 0 0-2Z' },
  layers: { get label() { return t('projects.icons.layers') }, path: 'M8 2 2.5 5 8 8l5.5-3ZM2.5 8 8 11l5.5-3M2.5 11 8 14l5.5-3' },
  shield: { get label() { return t('projects.icons.shield') }, path: 'M8 2 3 4v4c0 3.2 2.1 5.3 5 6 2.9-.7 5-2.8 5-6V4Z' },
  package: { get label() { return t('projects.icons.package') }, path: 'M8 2 2.5 5v6L8 14l5.5-3V5ZM2.5 5 8 8l5.5-3M8 8v6' },
  bug: { get label() { return t('projects.icons.bug') }, path: 'M5.5 5.5h5v5.5a2.5 2.5 0 0 1-5 0zM6.5 4a1.5 1.5 0 0 1 3 0M2.5 7h3M10.5 7h3M2.5 10.5h3M10.5 10.5h3' },
  wrench: { get label() { return t('projects.icons.wrench') }, path: 'M10.5 2.5a3 3 0 0 0-3 4.1L3 11.1 4.9 13l4.5-4.5a3 3 0 0 0 4.1-3l-1.8 1.8-1.4-1.4z' },
  sparkles: { get label() { return t('projects.icons.sparkles') }, path: 'M8 2 9.2 5.8 13 7l-3.8 1.2L8 12 6.8 8.2 3 7l3.8-1.2ZM12.5 10.5 13 12l1.5.5-1.5.5-.5 1.5-.5-1.5-1.5-.5 1.5-.5Z' },
  compass: { get label() { return t('projects.icons.compass') }, path: 'M8 2a6 6 0 1 0 0 12A6 6 0 0 0 8 2ZM10.5 5.5 9 9l-3.5 1.5L7 7Z' },
  key: { get label() { return t('projects.icons.key') }, path: 'M6 9.5a3 3 0 1 1 2.6-4.5H14v2.5h-2v2h-2v-2H8.6A3 3 0 0 1 6 9.5Z' },
  box: { get label() { return t('projects.icons.box') }, path: 'M3 4.5h10v8H3zM2.5 3h11v2h-11zM6.5 8h3' },
} as const satisfies Record<string, ProjectIconInfo>

export type ProjectIconKey = keyof typeof PROJECT_ICONS

export const PROJECT_ICON_KEYS = Object.keys(PROJECT_ICONS) as ProjectIconKey[]
export const DEFAULT_PROJECT_ICON: ProjectIconKey = PROJECT_ICON_KEYS[0]

export function isCustomProjectImage(key: string): boolean {
  return key.startsWith('data:image/')
}

function isProjectIconKey(key: string): key is ProjectIconKey {
  return key in PROJECT_ICONS
}

// Projetos gravados antes do catálogo podem ter letras em symbol: caem no ícone padrão.
export function projectIconOf(key: string): ProjectIconInfo {
  return PROJECT_ICONS[isProjectIconKey(key) ? key : DEFAULT_PROJECT_ICON]
}
