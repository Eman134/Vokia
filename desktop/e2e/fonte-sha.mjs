import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { gunzipSync } from 'node:zlib'
import { join } from 'node:path'

const PROTOTYPE_PATH = '../docs/prototipo/Design.html'
const BOARD_HOST_ID = '7565b7c6-dcf7-40a1-815b-781a23d2841c'
const PACKAGE_FILES_DIR = 'node_modules/@fontsource/geist/files'
const WEIGHTS = ['400', '500', '600']
const SUBSETS = ['cyrillic-ext', 'cyrillic', 'vietnamese', 'latin-ext', 'latin']
const FONT_FACE_RE = /\/\*\s*([a-z-]+)\s*\*\/\s*@font-face\s*\{([^}]*)\}/g
const DATA_URI_RE = /data:font\/woff2;base64,([A-Za-z0-9+/=]+)/

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex')
const decodeEntry = (entry) => (entry.compressed ? gunzipSync(Buffer.from(entry.data, 'base64')) : Buffer.from(entry.data, 'base64'))
const readManifest = (html) => JSON.parse(html.match(/<script type="__bundler\/manifest">([\s\S]*?)<\/script>/)[1])

function prototypeFaces(desktopDir) {
  const html = readFileSync(join(desktopDir, PROTOTYPE_PATH), 'utf8')
  const host = decodeEntry(readManifest(html)[BOARD_HOST_ID]).toString('utf8')
  const inner = readManifest(host)
  const faces = new Map()
  for (const entry of Object.values(inner).filter((value) => value.mime === 'text/css')) {
    const css = decodeEntry(entry).toString('utf8')
    for (const match of css.matchAll(FONT_FACE_RE)) {
      const [, subset, body] = match
      if (!body.includes("font-family: 'Geist'")) {
        continue
      }
      const weight = body.match(/font-weight:\s*(\d+)/)[1]
      const bytes = Buffer.from(body.match(DATA_URI_RE)[1], 'base64')
      faces.set(`${weight}/${subset}`, sha256(bytes))
    }
  }
  return faces
}

function packageFaces(desktopDir) {
  const faces = new Map()
  for (const weight of WEIGHTS) {
    for (const subset of SUBSETS) {
      const file = join(desktopDir, PACKAGE_FILES_DIR, `geist-${subset}-${weight}-normal.woff2`)
      faces.set(`${weight}/${subset}`, sha256(readFileSync(file)))
    }
  }
  return faces
}

const desktopDir = process.argv[2] ?? '.'
const prototype = prototypeFaces(desktopDir)
const pkg = packageFaces(desktopDir)
let different = 0
for (const key of [...pkg.keys()].sort()) {
  const same = prototype.get(key) === pkg.get(key)
  if (!same) {
    different += 1
  }
  console.log(`${same ? 'IGUAL' : 'DIFERENTE'} | ${key} | prototipo ${prototype.get(key)?.slice(0, 12) ?? 'ausente'} | pacote ${pkg.get(key).slice(0, 12)}`)
}
console.log(`TOTAL ${pkg.size} | PROTOTIPO ${prototype.size} | DIFERENTES ${different}`)
process.exitCode = different === 0 && prototype.size === pkg.size ? 0 : 1
