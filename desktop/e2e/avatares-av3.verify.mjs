// Conferência da Etapa AV-3 (critério 5 da nota): a arte de identityFamilies.ts vinda do registro é byte a byte a do HEAD.
// Uso a partir de desktop/: node e2e/avatares-av3.verify.mjs
// Trabalha em cópias na pasta temporária; não escreve no repositório.
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import './registrar-ts.mjs'

const IDENTITY_PATH = 'src/features/identities/identityFamilies.ts'
const PROFILES_PATH = 'src/features/identities/avatarProfiles.ts'
const BASE_CONCEPTS = ['lume', 'ambar', 'vesper', 'quarzo', 'onix', 'selene']
const TYPE_IMPORT = "import type { IdentityPaleta } from './identityFamilies'"
const TYPE_ALIAS = 'type IdentityPaleta = string'
const REPO_ROOT = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim()
const DESKTOP = 'desktop'

let failures = 0
function check(name, passed, observed = '') {
  if (!passed) failures++
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name}${passed ? '' : ` :: ${JSON.stringify(observed)}`}`)
}

const work = mkdtempSync(join(tmpdir(), 'vokia-av3-'))
try {
  const profilesSource = readFileSync(PROFILES_PATH, 'utf8')
  check('avatarProfiles.ts ainda importa o tipo com `import type` (sem ciclo em tempo de execução)', profilesSource.includes(TYPE_IMPORT), profilesSource.split('\n')[0])
  mkdirSync(join(work, 'novo'))
  mkdirSync(join(work, 'head'))
  const detached = profilesSource.replace(TYPE_IMPORT, TYPE_ALIAS)
  writeFileSync(join(work, 'novo', 'avatarProfiles.ts'), detached)
  writeFileSync(join(work, 'head', 'avatarProfiles.ts'), detached)
  // O Node exige a extensão no import; o resto do arquivo é a cópia fiel do atual.
  const currentIdentity = readFileSync(IDENTITY_PATH, 'utf8')
  check('identityFamilies.ts atual importa o registro por `./avatarProfiles`', currentIdentity.includes("from './avatarProfiles'"))
  writeFileSync(join(work, 'novo', 'identityFamilies.ts'), currentIdentity.replace("from './avatarProfiles'", "from './avatarProfiles.ts'"))
  const headIdentity = execFileSync('git', ['show', `HEAD:${DESKTOP}/${IDENTITY_PATH}`], { encoding: 'utf8', cwd: REPO_ROOT, maxBuffer: 16 * 1024 * 1024 })
  writeFileSync(join(work, 'head', 'identityFamilies.ts'), headIdentity)

  const load = (dir, file) => import(pathToFileURL(join(work, dir, file)).href)
  const registry = await load('head', 'avatarProfiles.ts')
  const oldFamilies = (await load('head', 'identityFamilies.ts')).IDENTITY_FAMILIES
  const newFamilies = (await load('novo', 'identityFamilies.ts')).IDENTITY_FAMILIES
  const conceptsOf = (families) => Object.fromEntries(families.flatMap((family) => family.concepts).map((concept) => [concept.id, concept]))
  const oldConcepts = conceptsOf(oldFamilies)
  const newConcepts = conceptsOf(newFamilies)

  for (const id of BASE_CONCEPTS) {
    const fromRegistry = registry.renderAvatarArt(registry.resolveAvatarProfile(id))
    check(`HEAD: o art de "${id}" em identityFamilies.ts é IGUAL (byte a byte, ${oldConcepts[id].art.length} caracteres) à saída do registro`, oldConcepts[id].art === fromRegistry, { head: oldConcepts[id].art.length, registro: fromRegistry.length })
    check(`NOVO: o art de "${id}" no identityFamilies.ts atual é IGUAL ao do HEAD`, newConcepts[id].art === oldConcepts[id].art, { novo: newConcepts[id].art.length, head: oldConcepts[id].art.length })
  }
  const metaOf = (concept) => JSON.stringify({ id: concept.id, label: concept.label, recurso: concept.recurso, estilo: concept.estilo, paleta: concept.paleta })
  check('NOVO: metadados dos 6 conceitos (id, label, recurso, estilo, paleta) iguais aos do HEAD', BASE_CONCEPTS.every((id) => metaOf(newConcepts[id]) === metaOf(oldConcepts[id])))
  const ids = (families) => families.map((family) => `${family.id}:${family.concepts.map((concept) => concept.id).join(',')}`)
  check('NOVO: mesmas famílias e mesma ordem de conceitos que no HEAD', JSON.stringify(ids(newFamilies)) === JSON.stringify(ids(oldFamilies)), { novo: ids(newFamilies).length, head: ids(oldFamilies).length })
  const others = Object.keys(oldConcepts).filter((id) => !BASE_CONCEPTS.includes(id))
  check(`NOVO: os outros ${others.length} conceitos (demais famílias) têm art idêntico ao do HEAD`, others.every((id) => newConcepts[id]?.art === oldConcepts[id].art), others.filter((id) => newConcepts[id]?.art !== oldConcepts[id].art))
  const distinct = new Set(BASE_CONCEPTS.map((id) => newConcepts[id].art))
  check('NOVO: cada um dos 6 conceitos recebeu a arte do próprio perfil (6 artes distintas, nenhuma trocada)', distinct.size === BASE_CONCEPTS.length && BASE_CONCEPTS.every((id) => newConcepts[id].art === registry.renderAvatarArt(registry.resolveAvatarProfile(id))))
} finally {
  rmSync(work, { recursive: true, force: true })
}
console.log(failures === 0 ? 'RESULTADO: PASSOU' : `RESULTADO: FALHOU (${failures})`)
process.exit(failures === 0 ? 0 : 1)
