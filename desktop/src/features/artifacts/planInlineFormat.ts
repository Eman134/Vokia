// Enriquece texto de planos (What, Why, Task, Steps, Done when, Limits) com crases
// em caminhos de arquivo, comandos e identificadores técnicos sem crases explícitas.

const PROTECTED_SEGMENT = /`+[^`]*`+|\[[^\]]+\]\([^)]+\)|https?:\/\/[^\s<>\])"']+/g

const FILE_EXT = 'ts|tsx|js|mjs|cjs|vue|json|css|scss|rs|md|toml|sql|ya?ml|html|svg|sh|ps1'
const TECH_TOKEN = new RegExp(
  [
    // Comandos shell comuns (ex: cd desktop && npm run typecheck, cd desktop && node --test tests/foo.mjs)
    String.raw`(?:cd\s+[^\s;&|,.)]+\s*&&\s*)?(?:npm\s+(?:run\s+[\w:-]+|test|install|ci)|pnpm\s+(?:run\s+[\w:-]+|test|install)|node\s+(?:--test\s+)?[^\s;&|,.)]+|cargo\s+(?:test|check|build|clippy)(?:\s+[^\s;&|,.)]+)*)`,
    // Módulos prefixados (ex: node:test, node:assert/strict)
    String.raw`node:[a-zA-Z0-9_/-]+`,
    // Caminhos com extensão conhecida ou >= 2 barras (ex: desktop/src/shell/contextMenu.ts, pt-BR.json)
    String.raw`(?:[\w*.-]+/)+[\w*.-]+\.(?:${FILE_EXT})\b`,
    String.raw`(?:[\w*.-]+/){2,}[\w*.-]*`,
    String.raw`\b[\w*.-]+\.(?:${FILE_EXT})\b`,
    // Chamadas de função (ex: useI18n(), createJiti(import.meta.url))
    String.raw`\b[a-zA-Z_][\w]*(?:\.[a-zA-Z_][\w]*)*\([^()\n]*\)`,
    // Acessos a propriedade (ex: event.defaultPrevented, import.meta.url)
    String.raw`\b[a-z_][a-zA-Z0-9_]*(?:\.[a-zA-Z_][a-zA-Z0-9_]*)+\b`,
    // Identificadores camelCase e snake_case
    String.raw`\b[a-z]+[A-Z][a-zA-Z0-9]*\b`,
    String.raw`\b[a-z0-9]+(?:_[a-z0-9]+)+\b`,
  ].join('|'),
  'g',
)

function wrapPlainSegment(segment: string): string {
  return segment.replace(TECH_TOKEN, (match, offset: number, source: string) => {
    const prev = offset > 0 ? source[offset - 1] : ''
    const next = offset + match.length < source.length ? source[offset + match.length] : ''
    // Evita envolver trechos colados dentro de outra palavra ou já entre crases.
    if (prev === '`' || next === '`') return match
    return `\`${match}\``
  })
}

export function enrichPlanInlineMarkdown(text: string): string {
  if (!text) return ''
  let out = ''
  let cursor = 0
  for (const match of text.matchAll(PROTECTED_SEGMENT)) {
    const index = match.index ?? 0
    if (index > cursor) {
      out += wrapPlainSegment(text.slice(cursor, index))
    }
    out += match[0]
    cursor = index + match[0].length
  }
  if (cursor < text.length) {
    out += wrapPlainSegment(text.slice(cursor))
  }
  return out
}
