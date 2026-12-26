import { t } from '../../i18n'

// Fora do compositor o texto segue sendo o link markdown; o rascunho usa formas curtas, que viram chips sem mudar de largura.
const ARTIFACT_PATTERN = /\[~ [^\]\s]+ ([^\]\s]+)\]/g
// Aceita um nível de colchetes no caminho (ex.: `[id].vue`).
const FILE_PATTERN = /\[\/ ((?:[^[\]\r\n]|\[[^[\]\r\n]*\])+)\]/g
const GROUP_PATTERN = /\[& ([^\]\s]+)\]/g

// Trecho que o chip esconde de cada lado do rótulo: `[~ `, `[/ `, `[& ` e `]`.
export const TOKEN_PREFIX_LENGTH = 3
export const TOKEN_SUFFIX_LENGTH = 1

export interface TokenSpan {
  start: number
  end: number
  value: string
}

function findTokens(text: string, pattern: RegExp): TokenSpan[] {
  return Array.from(text.matchAll(pattern), (match) => ({
    start: match.index,
    end: match.index + match[0].length,
    value: match[1] ?? '',
  }))
}

export const findArtifactTokens = (text: string): TokenSpan[] => findTokens(text, ARTIFACT_PATTERN)
export const findFileTokens = (text: string): TokenSpan[] => findTokens(text, FILE_PATTERN)
export const findGroupTokens = (text: string): TokenSpan[] => findTokens(text, GROUP_PATTERN)

export function artifactToken(artifactId: string): string {
  return `[~ ${t('team.composer.artifactToken')} ${artifactId}]`
}

export function groupToken(groupId: string): string {
  return `[& ${groupId}]`
}

// Colchete solto no caminho quebraria o token: nesse caso o rascunho leva o link markdown direto.
export function fileToken(path: string): string {
  const token = `[/ ${path}]`
  return findFileTokens(token)[0]?.value === path ? token : fileLink(path)
}

function fileLink(path: string): string {
  // O rótulo de link markdown não aceita colchetes (ex.: `[id].vue`); o chip mostra o nome vindo da URL.
  const name = (path.split(/[\\/]/).filter(Boolean).at(-1) ?? path).replace(/\[/g, '(').replace(/\]/g, ')')
  const url = path.replace(/ /g, '%20').replace(/\(/g, '%28').replace(/\)/g, '%29')
  return `[${name}](file://${url})`
}

export interface TokenTitles {
  artifact: (artifactId: string) => string | null
  group: (groupId: string) => string | null
}

export function expandDraftTokens(text: string, titles: TokenTitles): string {
  return text
    .replace(FILE_PATTERN, (_token, path: string) => fileLink(path))
    .replace(ARTIFACT_PATTERN, (_token, id: string) => `[${titles.artifact(id) ?? id}](artifact://${id})`)
    .replace(GROUP_PATTERN, (_token, id: string) => `[${titles.group(id) ?? id}](artifact-group:${id})`)
}
