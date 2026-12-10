export interface CodeToken {
  text: string
  className: string
}

const CODE_EXTENSIONS = new Set([
  'ts',
  'tsx',
  'js',
  'jsx',
  'mjs',
  'cjs',
  'vue',
  'html',
  'htm',
  'xml',
  'svg',
  'css',
  'scss',
  'json',
  'rs',
  'py',
  'go',
  'java',
  'kt',
  'cs',
  'cpp',
  'c',
  'h',
  'sh',
  'bash',
  'ps1',
  'yaml',
  'yml',
  'toml',
  'sql',
  'md',
  'mdx',
])

const KEYWORDS = new Set([
  'import',
  'export',
  'from',
  'default',
  'const',
  'let',
  'var',
  'function',
  'async',
  'await',
  'return',
  'if',
  'else',
  'for',
  'while',
  'switch',
  'case',
  'break',
  'continue',
  'try',
  'catch',
  'finally',
  'throw',
  'new',
  'class',
  'extends',
  'implements',
  'interface',
  'type',
  'enum',
  'pub',
  'fn',
  'struct',
  'impl',
  'use',
  'mod',
  'match',
  'mut',
  'ref',
  'def',
  'elif',
  'pass',
  'with',
  'as',
  'in',
  'of',
  'select',
  'where',
  'insert',
  'update',
  'delete',
  'create',
  'table',
])

const LITERALS = new Set(['true', 'false', 'null', 'undefined', 'None', 'True', 'False', 'self', 'this', 'super'])

const TOKEN_REGEX =
  /(\/\/.*$|#.*$|<!--[\s\S]*?-->|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|<\/?[A-Za-z][\w:-]*|\b\d+(?:\.\d+)?\b|\b[A-Za-z_][\w$-]*\b)/g

export function isCodeFileExtension(ext: string): boolean {
  return CODE_EXTENSIONS.has(ext.toLowerCase())
}

export function highlightCodeLine(line: string, ext: string): CodeToken[] {
  if (!line) return [{ text: '', className: 'text-ink' }]
  if (!isCodeFileExtension(ext)) return [{ text: line, className: 'text-ink' }]

  const tokens: CodeToken[] = []
  let lastIndex = 0
  TOKEN_REGEX.lastIndex = 0

  let match: RegExpExecArray | null
  while ((match = TOKEN_REGEX.exec(line)) !== null) {
    if (match.index > lastIndex) {
      tokens.push({ text: line.slice(lastIndex, match.index), className: 'text-ink' })
    }
    const word = match[0]
    let className = 'text-ink'

    if (word.startsWith('//') || word.startsWith('#') || word.startsWith('<!--')) {
      className = 'text-muted italic'
    } else if (word.startsWith('"') || word.startsWith("'") || word.startsWith('`')) {
      className = 'text-feature-green'
    } else if (word.startsWith('<')) {
      className = 'text-feature-blue font-medium'
    } else if (/^\d/.test(word) || LITERALS.has(word)) {
      className = 'text-feature-orange'
    } else if (KEYWORDS.has(word)) {
      className = 'text-feature-purple font-medium'
    } else if (line[match.index + word.length] === '(') {
      className = 'text-feature-blue'
    } else if (line[match.index + word.length] === ':') {
      className = 'text-project-teal'
    }

    tokens.push({ text: word, className })
    lastIndex = TOKEN_REGEX.lastIndex
  }

  if (lastIndex < line.length) {
    tokens.push({ text: line.slice(lastIndex), className: 'text-ink' })
  }
  return tokens
}
