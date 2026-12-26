// Falhas cobertas: link file:// corrompido para filimage.png, chip quebrado e:///..., preview duplicado por barra/esquema e marcador [arquivo] literal em mensagem com anexo.
// Execução: cd desktop && node --test tests/attachment-links-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const {
  ATTACHMENTS_HEADER,
  ATTACHMENTS_FOOTER,
  extractAttachments,
  fileUrlToPath,
  normalizePathKey,
} = jiti('../src/features/attachments/attachmentBlock.ts')
const { extractAgentVisualPreviews } = jiti('../src/features/attachments/visualPreviews.ts')
const { renderMarkdown } = jiti('../src/features/team/markdown.ts')

const WIN_ATTACHMENT_PATH =
  'C:\\Users\\Kayke\\AppData\\Roaming\\com.vokia.desktop\\temp\\attachments\\1\\c9303442635ad60a\\image.png'
const WIN_ATTACHMENT_FILE_URL =
  'file:///C:/Users/Kayke/AppData/Roaming/com.vokia.desktop/temp/attachments/1/c9303442635ad60a/image.png'
const WIN_ATTACHMENT_SLASH_PATH =
  'C:/Users/Kayke/AppData/Roaming/com.vokia.desktop/temp/attachments/1/c9303442635ad60a/image.png'

test('extractAttachments preserva links Markdown file:// e URLs file:// sem gerar chip quebrado', () => {
  const input = [
    `Veja a captura [image.png](${WIN_ATTACHMENT_FILE_URL}) e também ${WIN_ATTACHMENT_FILE_URL}.`,
    'Link localhost: [foto.png](file://localhost/C:/tmp%20dir/attachments/1/abcdef/foto.png).',
  ].join('\n')

  const result = extractAttachments(input)
  assert.equal(result.attachments.length, 0)
  assert.equal(result.text, input)
  assert.ok(!result.text.includes('filimage.png'))
})

test('extractAttachments extrai caminho inline cru e deduplica com bloco estruturado independente de barras', () => {
  const input = [
    `Analisando ${WIN_ATTACHMENT_SLASH_PATH} agora.`,
    '',
    ATTACHMENTS_HEADER,
    `- image.png (imagem, 42 KB): ${WIN_ATTACHMENT_PATH}`,
    ATTACHMENTS_FOOTER,
  ].join('\n')

  const result = extractAttachments(input)
  assert.equal(result.attachments.length, 1)
  assert.equal(result.attachments[0].path, WIN_ATTACHMENT_PATH)
  assert.equal(result.text, 'Analisando image.png agora.')
})

test('stripAttachmentMarkers remove [arquivo] redundante sem afetar links ou código inline', () => {
  const input = [
    'Olhe o erro [image.png] antes de mexer.',
    '[image.png]',
    `Link [image.png](${WIN_ATTACHMENT_FILE_URL}) e ref [image.png][ref] e código \`[image.png]\`.`,
    '',
    ATTACHMENTS_HEADER,
    `- image.png (imagem, 42 KB): ${WIN_ATTACHMENT_PATH}`,
    ATTACHMENTS_FOOTER,
  ].join('\n')

  const result = extractAttachments(input)
  assert.equal(result.attachments.length, 1)
  assert.equal(
    result.text,
    [
      'Olhe o erro antes de mexer.',
      '',
      `Link [image.png](${WIN_ATTACHMENT_FILE_URL}) e ref [image.png][ref] e código \`[image.png]\`.`,
    ].join('\n'),
  )

  const trailingMarker = extractAttachments(
    ['Veja a captura abaixo [image.png]', '', ATTACHMENTS_HEADER, `- image.png (imagem, 42 KB): ${WIN_ATTACHMENT_PATH}`, ATTACHMENTS_FOOTER].join('\n'),
  )
  assert.equal(trailingMarker.text, 'Veja a captura abaixo')
})

test('renderMarkdown renderiza file:// com data-file-link e caminho normalizado sem corromper para filimage.png', () => {
  const html = renderMarkdown(`Captura: [image.png](${WIN_ATTACHMENT_FILE_URL})`)
  assert.ok(html.includes('data-file-link'))
  assert.ok(html.includes(`title="${WIN_ATTACHMENT_SLASH_PATH}"`))
  assert.ok(html.includes('>image.png<'))
  assert.ok(!html.includes('filimage.png'))

  const localhostHtml = renderMarkdown('[doc.ts](file://localhost/C:/my%20repo/doc.ts#L10)')
  assert.ok(localhostHtml.includes('title="C:/my repo/doc.ts#L10"'))
  assert.ok(localhostHtml.includes('>doc.ts<'))
  assert.ok(localhostHtml.includes('>#L10<'))
})

test('extractAgentVisualPreviews gera 1 preview deduplicado para file:// e respeita alreadyShown com barras diferentes', () => {
  const text = `Veja [image.png](${WIN_ATTACHMENT_FILE_URL}) e ${WIN_ATTACHMENT_FILE_URL}`
  const previews = extractAgentVisualPreviews(text, undefined, undefined, [])
  assert.equal(previews.length, 1)
  assert.equal(previews[0].name, 'image.png')
  assert.equal(previews[0].path, WIN_ATTACHMENT_SLASH_PATH)

  const dedupedWithExisting = extractAgentVisualPreviews(text, undefined, undefined, [
    { name: 'image.png', label: 'imagem', size: '42 KB', path: WIN_ATTACHMENT_PATH },
  ])
  assert.equal(dedupedWithExisting.length, 0)

  const localhostPreviews = extractAgentVisualPreviews(
    'Arquivo file://localhost/C:/my%20repo/shot.png',
    undefined,
    undefined,
    [],
  )
  assert.equal(localhostPreviews.length, 1)
  assert.equal(localhostPreviews[0].path, 'C:/my repo/shot.png')
})

test('extractAgentVisualPreviews ignora capturas internas em prototype-inspections', () => {
  const winPath = 'C:\\Users\\Kayke\\AppData\\Local\\com.vokia.desktop\\prototype-inspections\\prototipo-1-frame-main-r2.png'
  const posixPath = '/tmp/cache/prototype-inspections/prototipo-1-frame-login-erro-r2.png'
  const previews = extractAgentVisualPreviews(
    `Verifiquei ${winPath}`,
    [{ target: winPath }, { target: posixPath }],
    undefined,
    [],
  )
  assert.equal(previews.length, 0)
})

test('fileUrlToPath e normalizePathKey normalizam esquemas file://, %20 e barras', () => {
  assert.equal(fileUrlToPath('file:///C:/a%20b/c.png'), 'C:/a b/c.png')
  assert.equal(fileUrlToPath('file://localhost/C:/a%20b/c.png'), 'C:/a b/c.png')
  assert.equal(fileUrlToPath('file:///var/tmp/a.png'), '/var/tmp/a.png')
  assert.equal(normalizePathKey('C:\\Users\\Test\\Image.PNG'), 'c:/users/test/image.png')
})
