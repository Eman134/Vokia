// Suporte seguro a HTML estilo GitHub Flavored Markdown (GFM) para preview de arquivos .md.
// Segue a allowlist de tags e atributos do GitHub, removendo comentários e qualquer vetor XSS.

import { escapeHtml } from './markdownMentions'

export type AssetResolver = (relativePath: string) => string

const ALLOWED_TAGS = new Set([
  'div', 'p', 'span', 'br', 'hr',
  'h1', 'h2', 'h3', 'h4', 'h5', 'h6',
  'strong', 'b', 'em', 'i', 'del', 's', 'strike', 'ins', 'mark', 'sub', 'sup', 'small',
  'code', 'pre', 'kbd', 'samp', 'var', 'abbr', 'q', 'blockquote',
  'ul', 'ol', 'li', 'dl', 'dt', 'dd',
  'table', 'thead', 'tbody', 'tfoot', 'tr', 'th', 'td',
  'details', 'summary', 'figure', 'figcaption',
  'a', 'img', 'picture', 'source',
])

const VOID_TAGS = new Set(['br', 'hr', 'img', 'source'])

const BLOCK_WRAPPER_TAGS = new Set([
  'div', 'table', 'thead', 'tbody', 'tfoot', 'tr', 'td', 'th',
  'details', 'summary', 'picture', 'figure', 'figcaption',
  'blockquote', 'ul', 'ol', 'li', 'dl', 'dt', 'dd', 'hr', 'br',
])

const INLINE_BLOCK_TAGS = new Set(['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'sub', 'sup', 'summary'])

const DANGEROUS_BLOCK = /<(script|style|iframe|object|form|svg)\b[^>]*>[\s\S]*?<\/\1\s*>/gi
const DANGEROUS_VOID = /<(embed|meta|link|base|input|button|textarea|select)\b[^>]*\/?>/gi
const HTML_COMMENT = /<!--[\s\S]*?-->/g
const HTML_TAG = /<\/?([a-zA-Z][a-zA-Z0-9]*)(\s[^<>]*?)?\s*\/?>/g
const ATTR_PATTERN = /([a-zA-Z_:][-a-zA-Z0-9_:.]*)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+)))?/g
const HTML_ENTITY = /&(?:#\d+|#x[0-9a-fA-F]+|[a-zA-Z][a-zA-Z0-9]{1,15});/g

const SAFE_ALIGN = new Set(['left', 'center', 'right', 'justify'])
const SAFE_VALIGN = new Set(['top', 'middle', 'bottom', 'baseline'])
const SAFE_DIM = /^\d+(?:%|px)?$/
const SAFE_INT = /^\d+$/
const SAFE_DATA_IMAGE = /^data:image\/(?:png|jpeg|jpg|webp|gif|svg\+xml);base64,[A-Za-z0-9+/=]+$/i
const SAFE_EXTERNAL_URL = /^https?:\/\//i
const SAFE_LINK_SCHEME = /^(?:https?:|mailto:|#)/i
const UNSAFE_SCHEME = /^[a-zA-Z][a-zA-Z0-9+.-]*:/

function isSafeRelativePath(value: string): boolean {
  const trimmed = value.trim()
  if (!trimmed || trimmed.startsWith('//')) return false
  return !UNSAFE_SCHEME.test(trimmed)
}

export function resolveRelativePath(baseFilePath: string, relativePath: string): string {
  const cleanRel = relativePath.trim().split(/[?#]/)[0]
  if (!cleanRel) return ''
  const useBackslash = baseFilePath.includes('\\') && !baseFilePath.includes('/')
  const normalizedBase = baseFilePath.replace(/\\/g, '/')
  const dir = normalizedBase.slice(0, normalizedBase.lastIndexOf('/'))
  const parts = dir.split('/').filter((segment, idx) => segment !== '' || idx === 0)
  for (const segment of cleanRel.replace(/\\/g, '/').split('/')) {
    if (!segment || segment === '.') continue
    if (segment === '..') {
      if (parts.length > 1) parts.pop()
      continue
    }
    parts.push(segment)
  }
  const joined = parts.join('/')
  return useBackslash ? joined.replace(/\//g, '\\') : joined
}

function sanitizeImageSrc(raw: string, resolveAsset?: AssetResolver): string | null {
  const value = raw.trim()
  if (!value) return null
  if (SAFE_EXTERNAL_URL.test(value) || SAFE_DATA_IMAGE.test(value)) return value
  if (value.startsWith('asset://') || value.startsWith('http://asset.localhost/')) return value
  if (isSafeRelativePath(value) && resolveAsset) {
    const resolved = resolveAsset(value)
    return resolved || null
  }
  return null
}

function sanitizeHref(raw: string): { href: string; external: boolean } | null {
  const value = raw.trim()
  if (!value) return null
  if (SAFE_EXTERNAL_URL.test(value)) return { href: value, external: true }
  if (SAFE_LINK_SCHEME.test(value)) return { href: value, external: false }
  if (isSafeRelativePath(value)) return { href: value, external: false }
  return null
}

function sanitizeAttributes(tag: string, rawAttrs: string, resolveAsset?: AssetResolver): string {
  const attrs: string[] = []
  const styles: string[] = []
  let isExternalLink = false

  for (const match of rawAttrs.matchAll(ATTR_PATTERN)) {
    const name = match[1].toLowerCase()
    const rawVal = (match[2] ?? match[3] ?? match[4] ?? '').replace(/&amp;/g, '&')
    if (name.startsWith('on') || name === 'style' || name === 'class' || name === 'id') continue

    if (name === 'align' && SAFE_ALIGN.has(rawVal.toLowerCase())) {
      const val = rawVal.toLowerCase()
      attrs.push(`align="${val}"`)
      if (tag === 'div' || tag === 'p' || tag === 'h1' || tag === 'h2' || tag === 'h3' || tag === 'td' || tag === 'th') {
        styles.push(`text-align:${val}`)
      }
      continue
    }

    if (name === 'valign' && SAFE_VALIGN.has(rawVal.toLowerCase())) {
      const val = rawVal.toLowerCase()
      styles.push(`vertical-align:${val}`)
      continue
    }

    if ((name === 'width' || name === 'height') && SAFE_DIM.test(rawVal.trim())) {
      if (tag === 'img' || tag === 'td' || tag === 'th' || tag === 'table') {
        const dim = rawVal.trim()
        attrs.push(`${name}="${dim}"`)
        if (tag === 'img' && /^\d+$/.test(dim)) {
          styles.push(`${name}:${dim}px`)
        } else if ((tag === 'td' || tag === 'th') && name === 'width') {
          styles.push(`width:${/^\d+$/.test(dim) ? `${dim}px` : dim}`)
        }
      }
      continue
    }

    if ((name === 'colspan' || name === 'rowspan') && (tag === 'td' || tag === 'th') && SAFE_INT.test(rawVal.trim())) {
      attrs.push(`${name}="${rawVal.trim()}"`)
      continue
    }

    if (name === 'start' && tag === 'ol' && SAFE_INT.test(rawVal.trim())) {
      attrs.push(`start="${rawVal.trim()}"`)
      continue
    }

    if (name === 'open' && tag === 'details') {
      attrs.push('open')
      continue
    }

    if (name === 'title' || (name === 'alt' && tag === 'img') || (name === 'dir' && (rawVal === 'ltr' || rawVal === 'rtl' || rawVal === 'auto'))) {
      attrs.push(`${name}="${escapeHtml(rawVal)}"`)
      continue
    }

    if (name === 'href' && tag === 'a') {
      const safe = sanitizeHref(rawVal)
      if (safe) {
        attrs.push(`href="${escapeHtml(safe.href)}"`)
        isExternalLink = safe.external
      }
      continue
    }

    if (name === 'src' && tag === 'img') {
      const safeSrc = sanitizeImageSrc(rawVal, resolveAsset)
      if (safeSrc) attrs.push(`src="${escapeHtml(safeSrc)}"`)
      continue
    }

    if (name === 'srcset' && tag === 'source') {
      const safeSrc = sanitizeImageSrc(rawVal, resolveAsset)
      if (safeSrc) attrs.push(`srcset="${escapeHtml(safeSrc)}"`)
      continue
    }

    if ((name === 'type' || name === 'media') && tag === 'source') {
      attrs.push(`${name}="${escapeHtml(rawVal)}"`)
    }
  }

  if (tag === 'a' && isExternalLink) {
    attrs.push('target="_blank"', 'rel="noopener noreferrer"')
  }
  if (tag === 'img') {
    attrs.push('class="inline-block max-w-full"', 'loading="lazy"')
  }
  if (styles.length > 0) {
    attrs.push(`style="${styles.join(';')}"`)
  }
  return attrs.length > 0 ? ` ${attrs.join(' ')}` : ''
}

export function sanitizeHtmlTag(rawTag: string, resolveAsset?: AssetResolver): string {
  const match = /^<(\/?)([a-zA-Z][a-zA-Z0-9]*)(\s[^<>]*?)?\s*(\/?)>$/.exec(rawTag)
  if (!match) return escapeHtml(rawTag)
  const isClosing = match[1] === '/'
  const tag = match[2].toLowerCase()
  const rawAttrs = match[3] ?? ''

  if (!ALLOWED_TAGS.has(tag)) return ''
  if (isClosing) return VOID_TAGS.has(tag) ? '' : `</${tag}>`

  const attrs = sanitizeAttributes(tag, rawAttrs, resolveAsset)
  return VOID_TAGS.has(tag) ? `<${tag}${attrs} />` : `<${tag}${attrs}>`
}

/** Remove comentários HTML e tags perigosas fora de blocos/trechos de código. */
export function stripHtmlCommentsAndDanger(source: string): string {
  const lines = source.replace(/\r\n?/g, '\n').split('\n')
  const out: string[] = []
  let fenceMarker: string | null = null
  let inComment = false

  for (const line of lines) {
    const fenceMatch = /^\s*(```|~~~)/.exec(line)
    if (!inComment && fenceMatch) {
      if (fenceMarker === null) {
        fenceMarker = fenceMatch[1]
      } else if (fenceMatch[1] === fenceMarker) {
        fenceMarker = null
      }
      out.push(line)
      continue
    }

    if (fenceMarker !== null) {
      out.push(line)
      continue
    }

    let current = line
    if (inComment) {
      const endIdx = current.indexOf('-->')
      if (endIdx < 0) continue
      current = current.slice(endIdx + 3)
      inComment = false
    }

    // Preserva inline code spans antes de remover comentários na linha
    const codeStash: string[] = []
    current = current.replace(/(`+)([^`][\s\S]*?)\1/g, (m) => `\u0001${codeStash.push(m) - 1}\u0001`)
    current = current.replace(HTML_COMMENT, '')

    const openComment = current.indexOf('<!--')
    if (openComment >= 0) {
      current = current.slice(0, openComment)
      inComment = true
    }

    current = current.replace(DANGEROUS_BLOCK, '').replace(DANGEROUS_VOID, '')
    current = current.replace(/\u0001(\d+)\u0001/g, (_, idx: string) => codeStash[Number(idx)])

    if (current.trim() !== '' || line.trim() === '') {
      out.push(current)
    }
  }

  return out.join('\n')
}

/** Verifica se a linha contém apenas tags HTML estruturais/contêiner (ex: <div align="center">, <td>, </table>). */
export function isStandaloneHtmlLine(line: string): boolean {
  const trimmed = line.trim()
  if (!trimmed.startsWith('<') || !trimmed.endsWith('>')) return false
  const stripped = trimmed.replace(HTML_TAG, '').trim()
  if (stripped !== '') return false
  const firstTag = /^<\/?([a-zA-Z][a-zA-Z0-9]*)/.exec(trimmed)?.[1]?.toLowerCase()
  return firstTag !== undefined && BLOCK_WRAPPER_TAGS.has(firstTag)
}

/** Sanitiza todas as tags HTML numa linha estrutural pura. */
export function renderStandaloneHtmlLine(line: string, resolveAsset?: AssetResolver): string {
  return line.trim().replace(HTML_TAG, (tag) => sanitizeHtmlTag(tag, resolveAsset))
}

/** Verifica se uma linha abre um bloco HTML inline-container (ex: <p>, <h1>, <h2>, <sub>, <summary>). */
export function startsHtmlInlineBlock(line: string): string | null {
  const trimmed = line.trim()
  const match = /^<([a-zA-Z][a-zA-Z0-9]*)(?:\s[^<>]*)?>$/.exec(trimmed)
  if (match && INLINE_BLOCK_TAGS.has(match[1].toLowerCase())) {
    return match[1].toLowerCase()
  }
  const singleLine = /^<([a-zA-Z][a-zA-Z0-9]*)(?:\s[^<>]*)?>[\s\S]*<\/\1\s*>$/.exec(trimmed)
  if (singleLine && INLINE_BLOCK_TAGS.has(singleLine[1].toLowerCase())) {
    return singleLine[1].toLowerCase()
  }
  return null
}

/** Substitui tags HTML permitidas e entidades por placeholders antes de escapar o texto restante. */
export function stashSafeInlineHtml(
  text: string,
  hold: (html: string) => string,
  resolveAsset?: AssetResolver,
): string {
  let result = text.replace(HTML_TAG, (rawTag) => {
    const sanitized = sanitizeHtmlTag(rawTag, resolveAsset)
    return sanitized ? hold(sanitized) : ''
  })
  result = result.replace(HTML_ENTITY, (entity) => hold(entity))
  return result
}

/** Gera um slug compatível com âncoras do GitHub (ex: "Anatomy of a Vokia agent" -> "anatomy-of-a-vokia-agent"). */
export function githubHeadingSlug(rawHeading: string): string {
  return rawHeading
    .replace(/<[^>]+>/g, '')
    .replace(/&(?:amp|nbsp|middot|mdash|ndash|lt|gt|quot|#39);/gi, ' ')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .toLowerCase()
    .trim()
    .replace(/[^\p{L}\p{N}\s-]/gu, '')
    .replace(/\s+/g, '-')
}

export function resolveMarkdownImageUrl(url: string, resolveAsset?: AssetResolver): string | null {
  return sanitizeImageSrc(url, resolveAsset)
}

/** Detecta se o texto contém HTML renderizável (tags permitidas ou comentários) fora de blocos/trechos de código. */
export function containsRenderableHtml(source: string): boolean {
  if (!source.includes('<')) return false
  const lines = source.replace(/\r\n?/g, '\n').split('\n')
  let fenceMarker: string | null = null

  for (const line of lines) {
    const fenceMatch = /^\s*(```|~~~)/.exec(line)
    if (fenceMatch) {
      if (fenceMarker === null) fenceMarker = fenceMatch[1]
      else if (fenceMatch[1] === fenceMarker) fenceMarker = null
      continue
    }
    if (fenceMarker !== null) continue

    const withoutCode = line.replace(/(`+)([^`][\s\S]*?)\1/g, '')
    if (withoutCode.includes('<!--')) return true
    for (const match of withoutCode.matchAll(HTML_TAG)) {
      if (ALLOWED_TAGS.has(match[1].toLowerCase())) return true
    }
  }
  return false
}
