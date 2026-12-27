import type { ArtifactKindId } from './artifactApi'

const SUMMARY_MAX_CHARS = 160
const MAX_TAGS = 5
const DEFAULT_KIND: ArtifactKindId = 'documento'
const TAG_PATTERN = /(?:^|\s)#([a-z0-9_-]{2,24})/gi
const KIND_PATTERNS: [ArtifactKindId, RegExp][] = [
  ['checklist', /^\s*-\s+\[[ xX]\]/m],
  ['decisao', /\b(decis[aã]o|decision|adr|alternativas|trade-?offs?)\b/i],
  ['arquitetura', /\b(arquitetura|architecture|mermaid|diagrama|componentes|fluxo)\b/i],
  ['especificacao', /\b(especifica[cç][aã]o|specification|requisitos|requirements|crit[eé]rios)\b/i],
]

export interface DetectedText {
  kind: ArtifactKindId
  summary: string
  tags: string[]
}

export function detectArtifact(raw: string): DetectedText {
  const lines = raw.split(/\r?\n/).map((line) => line.trim())
  const line = lines.find((text) => text !== '' && !text.startsWith('#') && !text.startsWith('```') && !text.startsWith('---')) ?? ''
  const summary = line.length > SUMMARY_MAX_CHARS ? `${line.slice(0, SUMMARY_MAX_CHARS - 3).trimEnd()}…` : line
  const tags = [...new Set([...raw.matchAll(TAG_PATTERN)].map((match) => match[1]!.toLowerCase()))].slice(0, MAX_TAGS)
  const kind = KIND_PATTERNS.find(([, pattern]) => pattern.test(raw))?.[0] ?? DEFAULT_KIND
  return { kind, summary, tags }
}
