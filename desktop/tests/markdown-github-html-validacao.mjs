import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import test from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { renderMarkdown } = jiti('../src/features/team/markdown.ts')
const { containsRenderableHtml, resolveRelativePath } = jiti('../src/features/team/markdownHtml.ts')

test('githubHtml renders README.md without raw HTML tags, comments, or double-escaped entities', () => {
  const readmePath = resolve(import.meta.dirname, '../../README.md')
  const readme = readFileSync(readmePath, 'utf8')
  const html = renderMarkdown(readme, [], {
    githubHtml: true,
    resolveAsset: (rel) => `asset://local/${resolveRelativePath('/repo/README.md', rel)}`,
  })

  // Nenhuma tag estrutural ou inline de HTML deve vazar escapada no README real
  for (const leaked of ['&lt;div', '&lt;h1', '&lt;h2', '&lt;p', '&lt;img', '&lt;table', '&lt;tr', '&lt;td', '&lt;sub', '&lt;kbd', '&lt;details', '&lt;summary', '&lt;!--']) {
    assert.equal(html.includes(leaked), false, `Tag ou comentário vazou escapado: ${leaked}`)
  }

  // Comentários HTML devem ser completamente removidos
  assert.equal(html.includes('Hero demo slot'), false)
  assert.equal(html.includes('Each row below has a commented'), false)

  // Entidades não podem ser duplamente escapadas
  assert.equal(html.includes('&amp;amp;'), false)
  assert.equal(html.includes('&amp;nbsp;'), false)

  // Estrutura GitHub preservada
  assert.match(html, /<div align="center" style="text-align:center">/)
  assert.match(html, /<img src="asset:\/\/local\/\/repo\/desktop\/src-tauri\/icons\/128x128\.png"/)
  assert.match(html, /<img src="asset:\/\/local\/\/repo\/docs\/assets\/vokia-anatomy\.svg"/)
  assert.match(html, /<h2 id="anatomy-of-a-vokia-agent">Anatomy of a Vokia agent<\/h2>/)
  assert.match(html, /<a href="#anatomy-of-a-vokia-agent">Anatomy →<\/a>/)
  assert.match(html, /<td width="58%" style="width:58%;vertical-align:middle">/)
  assert.match(html, /<details>/)
  assert.match(html, /<summary>Text version<\/summary>/)
  assert.match(html, /<kbd>/)
})

test('githubHtml sanitizes XSS vectors strictly', () => {
  const malicious = [
    '<script>alert(1)</script>',
    '<iframe src="https://evil.test"></iframe>',
    '<img src="https://ok.test/a.png" onerror="alert(2)" style="position:fixed" />',
    '<a href="javascript:alert(3)" onclick="alert(4)">click</a>',
    '<div onclick="x()" style="color:red" align="center">safe</div>',
    '<input type="text" value="x" />',
  ].join('\n\n')

  const html = renderMarkdown(malicious, [], { githubHtml: true })
  assert.equal(html.includes('<script'), false)
  assert.equal(html.includes('alert(1)'), false)
  assert.equal(html.includes('<iframe'), false)
  assert.equal(html.includes('onerror'), false)
  assert.equal(html.includes('onclick'), false)
  assert.equal(html.includes('javascript:'), false)
  assert.equal(html.includes('position:fixed'), false)
  assert.equal(html.includes('color:red'), false)
  assert.equal(html.includes('<input'), false)
  assert.match(html, /<div align="center" style="text-align:center">safe<\/div>/)
})

test('githubHtml preserves HTML tags and comments inside code blocks and inline code', () => {
  const sample = 'Use `<div>` e `<!-- ok -->`.\n\n```html\n<!-- comentario -->\n<div align="center">hi</div>\n```'
  const html = renderMarkdown(sample, [], { githubHtml: true })
  assert.match(html, /<code>&lt;div&gt;<\/code>/)
  assert.match(html, /<code>&lt;!-- ok --&gt;<\/code>/)
  assert.match(html, /&lt;!-- comentario --&gt;\n&lt;div align=&quot;center&quot;&gt;hi&lt;\/div&gt;/)
})

test('chat mode (default) still escapes raw HTML tags', () => {
  const html = renderMarkdown('<div align="center">hello</div>')
  assert.equal(html, '<p>&lt;div align=&quot;center&quot;&gt;hello&lt;/div&gt;</p>')
})

test('containsRenderableHtml detects safe HTML outside code and ignores code blocks or generics', () => {
  assert.equal(containsRenderableHtml('Texto simples sem HTML'), false)
  assert.equal(containsRenderableHtml('Use `<div>` ou `<table>` inline'), false)
  assert.equal(containsRenderableHtml('```html\n<div align="center">hi</div>\n```'), false)
  assert.equal(containsRenderableHtml('Tipo `Record<string, number>` e Promise<void>'), false)
  assert.equal(containsRenderableHtml('<script>alert(1)</script>'), false)
  assert.equal(containsRenderableHtml('<details><summary>Ver</summary></details>'), true)
  assert.equal(containsRenderableHtml('Pressione <kbd>Ctrl+K</kbd>'), true)
  assert.equal(containsRenderableHtml('<!-- comentário -->'), true)
})

test('taskList + githubHtml renders checkboxes with safe inline HTML and sanitizes XSS', () => {
  const md = '- [ ] Pressionar <kbd>Ctrl+K</kbd> &amp; conferir\n- [x] Ignorar <script>alert(1)</script>ok'
  const html = renderMarkdown(md, [], { taskList: true, githubHtml: true })
  assert.match(html, /data-check-index="0"/)
  assert.match(html, /data-check-index="1" checked/)
  assert.match(html, /<kbd>Ctrl\+K<\/kbd> &amp; conferir/)
  assert.equal(html.includes('<script'), false)
  assert.equal(html.includes('alert(1)'), false)
})
