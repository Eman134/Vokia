import assert from 'node:assert/strict'
import test from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { renderMarkdown } = jiti('../src/features/team/markdown.ts')

test('unescapes backslash-escaped punctuation outside code', () => {
  const html = renderMarkdown('3\\. Roteiro de fala\n0:00 a 0:25 \\| Abertura\n`a\\.b`')
  assert.match(html, /3\. Roteiro de fala/)
  assert.match(html, /0:00 a 0:25 \| Abertura/)
  assert.match(html, /<code>a\\\.b<\/code>/)
})

test('renders bold+italic, highlight, and multi-backtick inline code', () => {
  const html = renderMarkdown('***forte*** ==destaque== ``codigo `interno` aqui``')
  assert.match(html, /<strong><em>forte<\/em><\/strong>/)
  assert.match(html, /<mark[^>]*>destaque<\/mark>/)
  assert.match(html, /<code>codigo `interno` aqui<\/code>/)
})

test('renders images, autolinks, and tilde code fences', () => {
  const html = renderMarkdown('![logo](https://example.com/a.png) veja https://example.com/docs.\n~~~ts\nconst x = 1\n~~~')
  assert.match(html, /<img src="https:\/\/example\.com\/a\.png" alt="logo"/)
  assert.match(html, /<a href="https:\/\/example\.com\/docs"[^>]*>https:\/\/example\.com\/docs<\/a>\./)
  assert.match(html, /<pre><code class="language-ts">const x = 1<\/code><\/pre>/)
})

test('renders nested lists and ordered list start attribute', () => {
  const html = renderMarkdown('- Item 1\n  - Sub A\n  - Sub B\n3. Terceiro\n4. Quarto')
  assert.match(html, /<ul><li>Item 1<ul><li>Sub A<\/li><li>Sub B<\/li><\/ul><\/li><\/ul>/)
  assert.match(html, /<ol start="3"><li>Terceiro<\/li><li>Quarto<\/li><\/ol>/)
})
