// Verificação da Etapa AV-4: registro de avatares (arte, ordem e fallback por hash) igual ao do HEAD, e AVATAR_PROFILES sem mutação.
// Uso a partir de desktop/: node e2e/avatares-av4.verify.mjs. Trabalha em cópia na pasta temporária; não escreve no repositório.
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import './registrar-ts.mjs'

const PROFILES_PATH = 'src/features/identities/avatarProfiles.ts'
const SOURCE_DIR = 'src'
const MUTATION_PATTERN = 'AVATAR_PROFILES\\.(push|splice|unshift)|AVATAR_PROFILES\\s*=[^=]'
const EXPECTED_PROFILE_COUNT = 12
const FALLBACK_IDS = ['ember', 'vexa', 'kairo', 'sentry', 'oracle', 'bia', 'leo', 'zzz', 'meu-robo', 'a1', 'agente-x', 'x', '', '   ']
const REPO_ROOT = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim()
const DESKTOP = join(REPO_ROOT, 'desktop')

let failures = 0
function check(name, passed, observed = '') {
  if (!passed) failures += 1
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name}${passed ? '' : ` :: ${JSON.stringify(observed)}`}`)
}

const headSource = execFileSync('git', ['show', `HEAD:desktop/${PROFILES_PATH}`], { encoding: 'utf8', cwd: REPO_ROOT })
const scratch = mkdtempSync(join(tmpdir(), 'av4-head-'))
const headFile = join(scratch, 'avatarProfiles.head.ts')
writeFileSync(headFile, headSource)
const warn = console.warn
console.warn = () => {}
const head = await import(pathToFileURL(headFile).href)
const tree = await import(pathToFileURL(join(DESKTOP, PROFILES_PATH)).href)
console.warn = warn

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
check(`AVATAR_PROFILES: ${EXPECTED_PROFILE_COUNT} perfis, mesma ordem e mesmos dados que no HEAD`, tree.AVATAR_PROFILES.length === EXPECTED_PROFILE_COUNT && same(tree.AVATAR_PROFILES, head.AVATAR_PROFILES), tree.AVATAR_PROFILES.map((profile) => profile.id))
check('AVATAR_COLORS e AVATAR_SHAPES iguais aos do HEAD', same(tree.AVATAR_COLORS, head.AVATAR_COLORS) && same(tree.AVATAR_SHAPES, head.AVATAR_SHAPES))
const arts = head.AVATAR_PROFILES.map((profile) => [profile.id, head.renderAvatarArt(profile) === tree.renderAvatarArt(profile)])
check('arte (renderAvatarArt) dos 12 perfis é idêntica à do HEAD, byte a byte', arts.every(([, equal]) => equal), arts.filter(([, equal]) => !equal))
console.warn = () => {}
const fallbacks = FALLBACK_IDS.map((id) => [id, head.resolveAvatarProfile(id).id, tree.resolveAvatarProfile(id).id])
console.warn = warn
check(`fallback por hash de ${FALLBACK_IDS.length} ids (sem perfil do usuário) é o mesmo do HEAD`, fallbacks.every(([, before, after]) => before === after), fallbacks.filter(([, before, after]) => before !== after))
const userProfile = { id: 'meu-robo', nome: 'Meu Robô', forma: 'gota', cor: 'verde-agua', expressao: 'curioso' }
check('perfil do usuário resolve pelo id; sem ele o id cai no fallback e o array embutido não muda', tree.resolveAvatarProfile('meu-robo', [userProfile]) === userProfile && tree.resolveAvatarProfile('meu-robo').id === head.resolveAvatarProfile('meu-robo').id && tree.AVATAR_PROFILES.length === EXPECTED_PROFILE_COUNT)
check('embutido não é substituído por perfil do usuário com o mesmo id', tree.resolveAvatarProfile('lume', [{ ...userProfile, id: 'lume' }]) === tree.AVATAR_PROFILES[0])

const mutations = spawnSync('rg', ['-n', MUTATION_PATTERN, SOURCE_DIR], { cwd: DESKTOP, encoding: 'utf8' })
check('rg de push/splice/unshift/reatribuição em AVATAR_PROFILES em src volta vazio', mutations.status === 1 && mutations.stdout === '', mutations.stdout)

rmSync(scratch, { recursive: true, force: true })
console.log(`RESULTADO: ${failures === 0 ? 'PASSOU' : 'FALHOU'}`)
process.exitCode = failures === 0 ? 0 : 1
