import { t } from '../../i18n'

// Fora do compositor o texto segue sendo o link markdown; o rascunho usa a forma curta, que cabe na barra sem os colchetes e parênteses.
const TOKEN_PATTERN = /\[~ [^\]\s]+ ([^\]\s]+)\]/g

export interface ArtifactTokenSpan {
  start: number
  end: number
  artifactId: string
}

export function artifactToken(artifactId: string): string {
  return `[~ ${t('team.composer.artifactToken')} ${artifactId}]`
}

export function findArtifactTokens(text: string): ArtifactTokenSpan[] {
  if (!text.includes('[~ ')) return []
  return Array.from(text.matchAll(TOKEN_PATTERN), (match) => ({
    start: match.index ?? 0,
    end: (match.index ?? 0) + match[0].length,
    artifactId: match[1] ?? '',
  }))
}

export function expandArtifactTokens(text: string, titleOf: (artifactId: string) => string | null): string {
  return text.replace(TOKEN_PATTERN, (_token, artifactId: string) => `[${titleOf(artifactId) ?? artifactId}](artifact://${artifactId})`)
}
