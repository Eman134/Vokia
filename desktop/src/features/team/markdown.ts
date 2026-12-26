// Markdown mínimo para as mensagens do chat. Todo texto é escapado antes de virar HTML,
// então o resultado é seguro para v-html: nada digitado pelo usuário vira tag ou atributo.

import { t } from '../../i18n'
import { attachmentMarkerRe, fileUrlToPath, type Attachment } from '../attachments/attachmentBlock'
import {
  escapeHtml,
  FILE_ICON_SVG,
  highlightInlineMentions,
  highlightMessageRefs,
  messageRefFromCode,
  renderArtifactGroupLink,
  renderArtifactLink,
  renderAttachmentTag,
  type InlineMentions,
  type MentionAgent,
  type MentionArtifact,
  type MentionArtifactGroup,
  type MentionTask,
} from './markdownMentions'
import { CHIP_TONE_CLASSES, MESSAGE_CHIP_CLASSES } from './mentionChips'
import type { MessageLookup } from './messageRef'
import { parseProposal, PLAN_READY_MARKER } from '../backlog/planProposal'
import {
  githubHeadingSlug,
  isStandaloneHtmlLine,
  renderStandaloneHtmlLine,
  resolveMarkdownImageUrl,
  startsHtmlInlineBlock,
  stashSafeInlineHtml,
  stripHtmlCommentsAndDanger,
  type AssetResolver,
} from './markdownHtml'
import { quotedAuthor } from './quote'

interface FenceRules {
  open: RegExp
  close: RegExp
}

// No chat a cerca é estrita no fim da linha, para que "```npm run build```" numa linha continue sendo código inline, mas aceita recuo (ex.: dentro de listas).
const CHAT_FENCES: FenceRules = { open: /^\s*(```|~~~)\s*([\w+#.-]*)\s*$/, close: /^\s*(```|~~~)\s*$/ }
// Com taskList vale a regra de toggle_check e de artifactChecks.ts: toda linha que começa com ``` (após espaços) abre ou fecha cerca.
const TASK_FENCES: FenceRules = { open: /^\s*(```|~~~)\s*([\w+#.-]*).*$/, close: /^\s*(```|~~~)/ }
const HEADING = /^(#{1,6})\s+(.+?)\s*#*\s*$/
const RULE = /^\s*([-*_])(\s*\1){2,}\s*$/
const QUOTE = /^\s{0,3}>\s?(.*)$/
const UL_ITEM = /^(\s*)[-*+]\s+(.*)$/
const OL_ITEM = /^(\s*)(\d+)[.)]\s+(.*)$/
// Mesma regra de set_artifact_check no backend: só "- [ ]" e "- [x]", com o índice contado na ordem do texto fora de blocos de código.
const TASK_ITEM = /^\s*- \[( |x|X)\](.*)$/
const TABLE_SEPARATOR_CELL = /^:?-{1,}:?$/
const CODE_SPAN = /(`+)([^`][\s\S]*?)\1/g
const IMAGE = /!\[([^\]]*)\]\((https?:\/\/[^\s)]+|file:\/\/[^\s)]+|data:image\/(?:png|jpeg|webp|gif);base64,[^\s)]+)\)/g
const RELATIVE_IMAGE = /!\[([^\]]*)\]\(([^)\s]+)\)/g
const LINK = /\[([^\]]+)\]\((https?:\/\/[^\s)]+|mailto:[^\s)]+|file:\/\/[^\s)]+|artifact-group:(?:\/\/)?[^\s)]+|artifact:(?:\/\/)?[^\s)]+)\)/g
const RELATIVE_LINK = /\[([^\]]+)\]\((#[^\s)]+|(?![a-zA-Z][a-zA-Z0-9+.-]*:)[^\s)]+)\)/g
const ANGLE_AUTOLINK = /&lt;(https?:\/\/[^\s<>]+)&gt;/g
const BARE_URL = /(^|[\s(])(https?:\/\/[^\s<>\])"']+)/g
const BOLD_ITALIC = /\*\*\*(?=\S)(.+?)(?<=\S)\*\*\*|___(?=\S)(.+?)(?<=\S)___/g
const BOLD = /\*\*(?=\S)(.+?)(?<=\S)\*\*|__(?=\S)(.+?)(?<=\S)__/g
const STRIKE = /~~(?=\S)(.+?)(?<=\S)~~/g
const HIGHLIGHT = /==(?=\S)(.+?)(?<=\S)==/g
const ITALIC_STAR = /(^|[^*\w])\*(?=\S)([^*]+?)(?<=\S)\*(?!\*)/g
const ITALIC_UNDER = /(^|[^_\w])_(?=\S)([^_]+?)(?<=\S)_(?![_\w])/g
const PLACEHOLDER = /\u0000(\d+)\u0000/g

export interface MarkdownOptions {
  taskList?: boolean
  githubHtml?: boolean
  resolveAsset?: AssetResolver
  taskMentions?: readonly MentionTask[]
  artifactMentions?: readonly MentionArtifact[]
  artifactGroupMentions?: readonly MentionArtifactGroup[]
  findMessage?: MessageLookup
  attachments?: readonly Pick<Attachment, 'name'>[]
}

interface RenderContext {
  githubHtml: boolean
  resolveAsset?: AssetResolver
  attachmentMarker: RegExp | null
}

interface TaskCounter {
  next: number
}

function taskListItem(
  match: RegExpExecArray,
  index: number,
  mentions: InlineMentions,
  ctx?: RenderContext,
): string {
  const checked = match[1] === ' ' ? '' : ' checked'
  return `<li class="list-none"><label class="inline-flex cursor-pointer items-start gap-2"><input type="checkbox" class="mt-1 cursor-pointer" data-check-index="${index}"${checked}><span>${formatInline(match[2].trim(), mentions, ctx)}</span></label></li>`
}

function renderQuoteMention(author: string, quoted: readonly string[]): string {
  const label = escapeHtml(t('team.composer.replyingTo', { author }))
  return `<div><span class="${MESSAGE_CHIP_CLASSES} ${CHIP_TONE_CLASSES.quote}" title="${escapeHtml(quoted.join('\n'))}"><span class="truncate">↩ ${label}</span></span></div>`
}

function startsBlock(line: string, fences: FenceRules, ctx?: RenderContext): boolean {
  return (
    fences.open.test(line) ||
    HEADING.test(line) ||
    RULE.test(line) ||
    QUOTE.test(line) ||
    UL_ITEM.test(line) ||
    OL_ITEM.test(line) ||
    (ctx?.githubHtml === true && (isStandaloneHtmlLine(line) || startsHtmlInlineBlock(line) !== null))
  )
}

type TableAlign = 'left' | 'center' | 'right' | null

function splitTableRow(line: string): string[] {
  let trimmed = line.trim()
  if (trimmed.startsWith('|')) trimmed = trimmed.slice(1)
  if (trimmed.endsWith('|') && !trimmed.endsWith('\\|')) trimmed = trimmed.slice(0, -1)

  const cells: string[] = []
  let current = ''
  let inCode = false

  for (let i = 0; i < trimmed.length; i++) {
    const ch = trimmed[i]
    if (ch === '\\' && !inCode && i + 1 < trimmed.length && trimmed[i + 1] === '|') {
      current += '|'
      i++
      continue
    }
    if (ch === '`') inCode = !inCode
    if (ch === '|' && !inCode) {
      cells.push(current.trim())
      current = ''
      continue
    }
    current += ch
  }
  cells.push(current.trim())
  return cells
}

function parseTableAlignments(line: string, expectedCols: number): TableAlign[] | null {
  if (!line.includes('|')) return null
  const cells = splitTableRow(line)
  if (cells.length !== expectedCols) return null
  const alignments: TableAlign[] = []
  for (const cell of cells) {
    if (!TABLE_SEPARATOR_CELL.test(cell)) return null
    const left = cell.startsWith(':')
    const right = cell.endsWith(':')
    alignments.push(left && right ? 'center' : right ? 'right' : left ? 'left' : null)
  }
  return alignments
}

function parseTableHeader(lines: readonly string[], index: number): { headers: string[]; alignments: TableAlign[] } | null {
  if (index + 1 >= lines.length) return null
  const headerLine = lines[index]
  if (!headerLine.includes('|')) return null
  const headers = splitTableRow(headerLine)
  if (headers.length === 0) return null
  const alignments = parseTableAlignments(lines[index + 1], headers.length)
  if (!alignments) return null
  return { headers, alignments }
}

function renderTableCell(
  tag: 'th' | 'td',
  raw: string,
  align: TableAlign,
  mentions: InlineMentions,
  ctx?: RenderContext,
): string {
  const attr = align ? ` style="text-align:${align}"` : ''
  return `<${tag}${attr}>${formatInline(raw, mentions, ctx)}</${tag}>`
}

function renderFileLink(label: string, escapedUrl: string): string {
  const fullPath = fileUrlToPath(escapedUrl)

  const hashIndex = fullPath.indexOf('#')
  const pathOnly = hashIndex >= 0 ? fullPath.slice(0, hashIndex) : fullPath
  const anchor = hashIndex >= 0 ? fullPath.slice(hashIndex) : ''
  const fileName = pathOnly.split(/[\\/]/).filter(Boolean).at(-1) ?? (label || fullPath)
  const anchorHtml = anchor ? `<span class="text-muted">${anchor}</span>` : ''

  return `<span data-file-link class="${MESSAGE_CHIP_CLASSES} ${CHIP_TONE_CLASSES.file}" title="${fullPath}">${FILE_ICON_SVG}<span class="truncate">${fileName}</span>${anchorHtml}</span>`
}

function formatInline(
  raw: string,
  mentions: InlineMentions,
  ctx?: RenderContext,
): string {
  // Trechos já prontos (código e links) ficam guardados e só voltam no fim,
  // para que negrito, itálico e menções não mexam dentro deles.
  const stash: string[] = []
  const hold = (html: string): string => `\u0000${stash.push(html) - 1}\u0000`

  let text = raw.replace(/\u0000/g, '')
  text = text.replace(CODE_SPAN, (_, _ticks: string, code: string) =>
    hold(messageRefFromCode(code.trim(), mentions.findMessage) ?? `<code>${escapeHtml(code.trim())}</code>`),
  )
  if (ctx?.githubHtml) {
    text = stashSafeInlineHtml(text, hold, ctx.resolveAsset)
  }
  if (ctx?.attachmentMarker) {
    text = text.replace(ctx.attachmentMarker, (_, name: string) => hold(renderAttachmentTag(name)))
  }
  text = escapeHtml(text)
  text = text.replace(IMAGE, (_, alt: string, url: string) =>
    hold(`<img src="${url}" alt="${alt}" class="my-1 max-w-full rounded-md border border-line" loading="lazy" />`),
  )
  if (ctx?.githubHtml) {
    text = text.replace(RELATIVE_IMAGE, (full, alt: string, url: string) => {
      const resolved = resolveMarkdownImageUrl(url, ctx.resolveAsset)
      if (!resolved) return full
      return hold(`<img src="${escapeHtml(resolved)}" alt="${alt}" class="my-1 max-w-full rounded-md border border-line" loading="lazy" />`)
    })
  }
  text = text.replace(LINK, (_, label: string, url: string) =>
    hold(
      url.startsWith('artifact-group:')
        ? renderArtifactGroupLink(label, url.replace(/^artifact-group:(?:\/\/)?/, ''))
        : url.startsWith('artifact:')
          ? renderArtifactLink(label, url.replace(/^artifact:(?:\/\/)?/, ''))
          : url.startsWith('file://')
            ? renderFileLink(label, url)
            : `<a href="${url}" target="_blank" rel="noopener noreferrer">${label}</a>`,
    ),
  )
  if (ctx?.githubHtml) {
    text = text.replace(RELATIVE_LINK, (_, label: string, url: string) =>
      hold(`<a href="${url}">${label}</a>`),
    )
  }
  text = text.replace(ANGLE_AUTOLINK, (_, url: string) =>
    hold(`<a href="${url}" target="_blank" rel="noopener noreferrer">${url}</a>`),
  )
  text = text.replace(BARE_URL, (_, prefix: string, rawUrl: string) => {
    const clean = rawUrl.replace(/[.,;:!?]+$/, '')
    const trailing = rawUrl.slice(clean.length)
    return `${prefix}${hold(`<a href="${clean}" target="_blank" rel="noopener noreferrer">${clean}</a>`)}${trailing}`
  })
  text = text
    .replace(BOLD_ITALIC, (_, a: string | undefined, b: string | undefined) => `<strong><em>${a ?? b}</em></strong>`)
    .replace(BOLD, (_, a: string | undefined, b: string | undefined) => `<strong>${a ?? b}</strong>`)
    .replace(STRIKE, '<del>$1</del>')
    .replace(HIGHLIGHT, '<mark class="rounded-sm bg-warn-soft px-0.5 text-ink">$1</mark>')
    .replace(ITALIC_STAR, '$1<em>$2</em>')
    .replace(ITALIC_UNDER, '$1<em>$2</em>')
    .replace(/\\([\\`*_{}[\]()#+\-.!|~])/g, '$1')
    .replace(/\\(&amp;|&lt;|&gt;|&quot;|&#39;)/g, '$1')
  text = highlightMessageRefs(text, mentions.findMessage, hold)
  text = highlightInlineMentions(text, mentions)
  return text.replace(PLACEHOLDER, (_, index: string) => stash[Number(index)])
}

interface ParsedListLine {
  indent: number
  tag: 'ul' | 'ol'
  start: number
  content: string
  taskMatch: RegExpExecArray | null
}

function parseListLine(line: string, tasks: TaskCounter | null): ParsedListLine | null {
  const ul = UL_ITEM.exec(line)
  if (ul) {
    return {
      indent: ul[1].length,
      tag: 'ul',
      start: 1,
      content: ul[2],
      taskMatch: tasks !== null ? TASK_ITEM.exec(line) : null,
    }
  }
  const ol = OL_ITEM.exec(line)
  if (ol) {
    return {
      indent: ol[1].length,
      tag: 'ol',
      start: Number(ol[2]),
      content: ol[3],
      taskMatch: null,
    }
  }
  return null
}

function renderNestedList(
  lines: readonly string[],
  startIdx: number,
  endIdx: number,
  mentions: InlineMentions,
  tasks: TaskCounter | null,
  ctx?: RenderContext,
): { html: string; nextIdx: number } {
  const first = parseListLine(lines[startIdx], tasks)
  if (!first) return { html: '', nextIdx: startIdx + 1 }
  const baseIndent = first.indent
  const tag = first.tag
  const startAttr = tag === 'ol' && first.start !== 1 ? ` start="${first.start}"` : ''
  const items: string[] = []
  let i = startIdx

  while (i < endIdx) {
    const parsed = parseListLine(lines[i], tasks)
    if (!parsed || parsed.indent < baseIndent || (parsed.indent === baseIndent && parsed.tag !== tag)) {
      break
    }
    if (parsed.indent > baseIndent) {
      const nested = renderNestedList(lines, i, endIdx, mentions, tasks, ctx)
      if (items.length > 0) {
        const last = items[items.length - 1]
        items[items.length - 1] = last.replace(/<\/li>$/, `${nested.html}</li>`)
      } else {
        items.push(`<li>${nested.html}</li>`)
      }
      i = nested.nextIdx
      continue
    }
    const li =
      parsed.taskMatch && tasks
        ? taskListItem(parsed.taskMatch, tasks.next++, mentions, ctx)
        : `<li>${formatInline(parsed.content, mentions, ctx)}</li>`
    items.push(li)
    i++
  }

  return { html: `<${tag}${startAttr}>${items.join('')}</${tag}>`, nextIdx: i }
}

function renderBlocks(
  lines: readonly string[],
  mentions: InlineMentions,
  tasks: TaskCounter | null = null,
  ctx?: RenderContext,
): string {
  const html: string[] = []
  const fences = tasks === null ? CHAT_FENCES : TASK_FENCES
  let i = 0

  while (i < lines.length) {
    const line = lines[i]

    const fence = fences.open.exec(line)
    if (fence) {
      const marker = fence[1]
      const indentLen = line.length - line.trimStart().length
      const code: string[] = []
      i++
      while (i < lines.length) {
        const closeMatch = fences.close.exec(lines[i])
        if (closeMatch && closeMatch[1] === marker) break
        const rawLine = lines[i]
        const stripped =
          indentLen > 0 && rawLine.startsWith(' '.repeat(indentLen)) ? rawLine.slice(indentLen) : rawLine
        code.push(stripped)
        i++
      }
      i++ // pula a cerca de fechamento (ou o fim do texto)
      const langName = fence[2] ? escapeHtml(fence[2]) : ''
      const lang = langName ? ` class="language-${langName}"` : ''
      const copyLabel = escapeHtml(t('common.copy'))
      html.push(
        `<div data-code-block class="my-1 overflow-hidden rounded-md border border-line bg-surface"><div class="flex items-center justify-between gap-2 border-b border-line/70 bg-surface-2/60 px-3 py-1 text-micro text-muted"><span class="font-mono">${langName}</span><button type="button" data-copy-code class="inline-flex cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 text-micro font-medium text-muted transition-colors hover:bg-hover hover:text-ink">${copyLabel}</button></div><pre><code${lang}>${escapeHtml(code.join('\n'))}</code></pre></div>`,
      )
      continue
    }

    if (line.trim() === '') {
      i++
      continue
    }

    if (ctx?.githubHtml) {
      if (isStandaloneHtmlLine(line)) {
        html.push(renderStandaloneHtmlLine(line, ctx.resolveAsset))
        i++
        continue
      }
      const inlineBlockTag = startsHtmlInlineBlock(line)
      if (inlineBlockTag !== null) {
        const closeRe = new RegExp(`</${inlineBlockTag}\\s*>`, 'i')
        const blockLines: string[] = [line.trim()]
        i++
        if (!closeRe.test(blockLines[0])) {
          while (i < lines.length) {
            blockLines.push(lines[i].trim())
            const done = closeRe.test(lines[i])
            i++
            if (done) break
          }
        }
        html.push(formatInline(blockLines.join(' '), mentions, ctx))
        continue
      }
    }

    const heading = HEADING.exec(line)
    if (heading) {
      const level = ctx?.githubHtml ? heading[1].length : Math.min(6, heading[1].length + 2)
      const idAttr = ctx?.githubHtml ? ` id="${githubHeadingSlug(heading[2])}"` : ''
      html.push(`<h${level}${idAttr}>${formatInline(heading[2], mentions, ctx)}</h${level}>`)
      i++
      continue
    }

    if (RULE.test(line)) {
      html.push('<hr>')
      i++
      continue
    }

    if (QUOTE.test(line)) {
      const quoted: string[] = []
      while (i < lines.length && QUOTE.test(lines[i])) {
        quoted.push(QUOTE.exec(lines[i])![1])
        i++
      }
      const author = quotedAuthor(quoted[0])
      html.push(
        author === null
          ? `<blockquote>${renderBlocks(quoted, mentions, null, ctx)}</blockquote>`
          : renderQuoteMention(author, quoted.slice(1)),
      )
      continue
    }

    if (UL_ITEM.test(line) || OL_ITEM.test(line)) {
      const list = renderNestedList(lines, i, lines.length, mentions, tasks, ctx)
      html.push(list.html)
      i = list.nextIdx
      continue
    }

    const table = parseTableHeader(lines, i)
    if (table) {
      const { headers, alignments } = table
      const headerHtml = headers
        .map((cell, col) => renderTableCell('th', cell, alignments[col], mentions, ctx))
        .join('')
      i += 2
      const bodyRows: string[] = []
      while (i < lines.length && lines[i].trim() !== '' && lines[i].includes('|') && !startsBlock(lines[i], fences, ctx)) {
        const cells = splitTableRow(lines[i])
        const rowHtml = headers
          .map((_, col) => renderTableCell('td', cells[col] ?? '', alignments[col], mentions, ctx))
          .join('')
        bodyRows.push(`<tr>${rowHtml}</tr>`)
        i++
      }
      const tbody = bodyRows.length > 0 ? `<tbody>${bodyRows.join('')}</tbody>` : ''
      html.push(`<div class="overflow-x-auto"><table><thead><tr>${headerHtml}</tr></thead>${tbody}</table></div>`)
      continue
    }

    const paragraph: string[] = []
    while (
      i < lines.length &&
      lines[i].trim() !== '' &&
      !startsBlock(lines[i], fences, ctx) &&
      !parseTableHeader(lines, i)
    ) {
      paragraph.push(formatInline(lines[i], mentions, ctx))
      i++
    }
    html.push(`<p>${paragraph.join('<br>')}</p>`)
  }

  return html.join('')
}

const PROTOCOL_LINE_PATTERN = /^#(plano-pronto|estimativa|lote|roteiro|risco|etiquetas)\b/im
const INLINE_PROTOCOL_MARKERS = /(^|\s)(#(?:plano-pronto|estimativa|lote|roteiro|risco|etiquetas)\b)/gi
const SECTION_LABEL_PATTERN = /^(Descrição|Critérios|Plano|Objetivo|Perguntas em aberto|Decisão arquitetural):(?:\s*(.*))?$/gm

function formatProtocolToMarkdown(raw: string, agents: readonly MentionAgent[] = []): string {
  const expanded = raw.replace(INLINE_PROTOCOL_MARKERS, (_full, prefix: string, marker: string) =>
    prefix === '' ? marker : `\n${marker}`,
  )
  const lines = expanded.split(/\r?\n/)
  const firstMarkerIdx = lines.findIndex((line) => PROTOCOL_LINE_PATTERN.test(line.trim()))
  const prefix = firstMarkerIdx > 0 ? lines.slice(0, firstMarkerIdx).join('\n').trim() : ''
  const protocolBody = firstMarkerIdx >= 0 ? lines.slice(firstMarkerIdx).join('\n') : expanded
  const normalizedBody = protocolBody.includes(PLAN_READY_MARKER)
    ? protocolBody
    : `${PLAN_READY_MARKER}\n${protocolBody}`

  const parsed = parseProposal(normalizedBody)
  const parts: string[] = []

  if (prefix) parts.push(`**${prefix.replace(/:$/, '')}**`)
  if (parsed.estimate) parts.push(`- **${t('team.markdown.estimate')}:** \`${parsed.estimate}\``)
  if (parsed.risk) parts.push(`- **${t('team.markdown.risk')}:** ${parsed.risk}`)
  if (parsed.tags.length > 0) {
    parts.push(`- **${t('team.markdown.tags')}:** ${parsed.tags.map((tag) => `\`${tag}\``).join(' ')}`)
  }

  for (const lot of parsed.lots) {
    const meta = lot.meta ? ` *(${lot.meta})*` : ''
    parts.push(`\n#### ${t('team.markdown.lotHeading', { n: lot.n, title: lot.title })}${meta}`)
    if (lot.tasks) parts.push(`- **${t('team.markdown.tasks')}:** ${lot.tasks}`)
    const s = lot.script
    if (s) {
      const metaLine: string[] = []
      if (s.who) {
        const displayWho = agents.find((a) => a.id === s.who)?.name ?? s.who
        metaLine.push(`**${t('team.markdown.agent')}:** @${displayWho}`)
      }
      if (s.model) metaLine.push(`**${t('team.markdown.model')}:** ${s.model}`)
      if (s.after && s.after.length > 0) {
        metaLine.push(`**${t('team.markdown.after')}:** ${t('team.markdown.afterLot', { lots: s.after.join(', ') })}`)
      }
      if (metaLine.length > 0) parts.push(`- ${metaLine.join(' · ')}`)
      if (s.block.context) parts.push(`- **${t('team.markdown.context')}:** ${s.block.context}`)
      if (s.block.files.length > 0) {
        parts.push(`- **${t('team.markdown.files')}:** ${s.block.files.map((f) => `\`${f}\``).join(', ')}`)
      }
      if (s.block.steps.length > 0) {
        parts.push(`**${t('team.markdown.steps')}:**`)
        s.block.steps.forEach((step, idx) => parts.push(`${idx + 1}. ${step}`))
      }
      if (s.block.done.length > 0) {
        parts.push(`**${t('team.markdown.doneCriteria')}:**`)
        s.block.done.forEach((done) => parts.push(`- [ ] ${done}`))
      }
      if (s.block.limits.length > 0) {
        parts.push(`**${t('team.markdown.limits')}:**`)
        s.block.limits.forEach((limit) => parts.push(`- ${limit}`))
      }
    }
  }

  if (parsed.summary) parts.push(`\n${parsed.summary}`)
  return parts.join('\n').trim() || raw
}

function normalizeRichText(source: string, agents: readonly MentionAgent[] = []): string {
  const trimmed = source.trim()
  if (trimmed === '') return source
  if (
    PROTOCOL_LINE_PATTERN.test(trimmed) ||
    (trimmed.includes(PLAN_READY_MARKER) && (trimmed.includes('#lote ') || trimmed.includes('#roteiro ')))
  ) {
    return formatProtocolToMarkdown(trimmed, agents)
  }
  return source.replace(SECTION_LABEL_PATTERN, (_, label: string, rest: string | undefined) =>
    rest && rest.trim() !== '' ? `\n**${label}:** ${rest.trim()}` : `\n**${label}:**\n`,
  )
}

/** Converte o texto de uma mensagem em HTML seguro. `agents` são os agentes reais, destacados com o ícone quando citados. */
export function renderMarkdown(
  source: string,
  agents: readonly MentionAgent[] = [],
  options: MarkdownOptions = {},
): string {
  // Com taskList, "- [ ]" vira checkbox numerado (data-check-index); citações não entram na contagem.
  const tasks = options.taskList ? { next: 0 } : null
  const prepared = options.githubHtml ? stripHtmlCommentsAndDanger(source) : source
  const normalized = options.githubHtml ? prepared : normalizeRichText(prepared, agents)
  const ctx: RenderContext = {
    githubHtml: options.githubHtml === true,
    resolveAsset: options.resolveAsset,
    attachmentMarker: attachmentMarkerRe(options.attachments ?? []),
  }
  return renderBlocks(
    normalized.replace(/\r\n?/g, '\n').split('\n'),
    {
      agents,
      tasks: options.taskMentions ?? [],
      artifacts: options.artifactMentions ?? [],
      artifactGroups: options.artifactGroupMentions ?? [],
      findMessage: options.findMessage ?? (() => null),
    },
    tasks,
    ctx,
  )
}
