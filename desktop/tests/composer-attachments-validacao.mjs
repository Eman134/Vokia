import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const __dirname = dirname(fileURLToPath(import.meta.url))
const sourcePath = resolve(__dirname, '../src/features/attachments/useComposerAttachments.ts')
const tsSource = readFileSync(sourcePath, 'utf8')

// Extract pure functions for isolated Node execution without Vue/Tauri runtime dependencies.
const fnBlockMatch = tsSource.match(
  /export function deduplicateFileName[\s\S]*?^export interface AttachmentBatch/m,
)
assert.ok(fnBlockMatch, 'Expected deduplicateFileName and insertAttachmentMarkers in useComposerAttachments.ts')

const jsCode = stripTypeScriptTypes(
  fnBlockMatch[0]
    .replace(/^export interface AttachmentBatch[\s\S]*$/m, '')
    .replace(/export function /g, 'function '),
)

const { deduplicateFileName, insertAttachmentMarkers } = new Function(
  `${jsCode}\nreturn { deduplicateFileName, insertAttachmentMarkers };`,
)()

// 1. deduplicateFileName
assert.equal(deduplicateFileName('image.png', []), 'image.png')
assert.equal(deduplicateFileName('image.png', ['other.png']), 'image.png')
assert.equal(deduplicateFileName('image.png', ['image.png']), 'image-2.png')
assert.equal(deduplicateFileName('image.png', ['image.png', 'image-2.png']), 'image-3.png')
assert.equal(deduplicateFileName('README', ['README']), 'README-2')
assert.equal(deduplicateFileName('.env', ['.env']), '.env-2')
assert.equal(deduplicateFileName('archive.tar.gz', ['archive.tar.gz']), 'archive.tar-2.gz')

// 2. insertAttachmentMarkers
assert.deepEqual(
  insertAttachmentMarkers('olá mundo', 4, 4, [{ name: 'image.png' }]),
  { text: 'olá [image.png]mundo', caret: 15 },
)
assert.deepEqual(
  insertAttachmentMarkers('antes depois', 6, 12, [{ name: 'image.png' }, { name: 'image-2.png' }]),
  { text: 'antes [image.png] [image-2.png]', caret: 31 },
)
assert.deepEqual(
  insertAttachmentMarkers('abc', 99, 100, [{ name: 'a.png' }]),
  { text: 'abc[a.png]', caret: 10 },
)
assert.deepEqual(
  insertAttachmentMarkers('abc', -5, 1, [{ name: 'a.png' }]),
  { text: '[a.png]bc', caret: 7 },
)

console.log('composer-attachments-validacao: OK')
