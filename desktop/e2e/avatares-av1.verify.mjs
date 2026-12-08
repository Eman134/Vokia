// Verificação da Etapa AV-1 (registro de perfis de avatar). Uso a partir de desktop/: node e2e/avatares-av1.verify.mjs
// Importa o módulo real (Node tira os tipos) e compara a arte com a do app já aprovada em identityFamilies.ts.
import { readFileSync } from 'node:fs'
import './registrar-ts.mjs'

const MODULE_PATH = new URL('../src/features/identities/avatarProfiles.ts', import.meta.url)
const FAMILIES_PATH = new URL('../src/features/identities/identityFamilies.ts', import.meta.url)
const EXPECTED_PROFILE_COUNT = 12
const GOTA_BODY_FRAGMENT = 'M32 5 C 26 16'
// Face "focado" da gota, copiada da nota da etapa (nenhum conceito de identityFamilies a usa).
const FOCADO_FACE = '<path d="M21 33 L28 34.5M43 33 L36 34.5" stroke="#1c1c21" stroke-width="2" stroke-linecap="round"></path><circle cx="25" cy="40" r="4.2" fill="#fff"></circle><circle cx="25" cy="41.2" r="2.1" fill="#1c1c21"></circle><circle cx="39" cy="40" r="4.2" fill="#fff"></circle><circle cx="39" cy="41.2" r="2.1" fill="#1c1c21"></circle><path d="M28 49 H36" stroke="#1c1c21" stroke-width="2" stroke-linecap="round"></path>'
const ID_PATTERN = /^[a-z0-9-]+$/
const PALETAS = ['quente', 'fria', 'neutra']

const mod = await import(MODULE_PATH.href)
const { IDENTITY_FAMILIES } = await import(FAMILIES_PATH.href)
const { AVATAR_COLORS, AVATAR_SHAPES, AVATAR_PROFILES, resolveAvatarProfile, renderAvatarArt } = mod

let failures = 0
function check(name, passed, observed = '') {
  if (!passed) failures++
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name}${passed ? '' : ` :: ${JSON.stringify(observed)}`}`)
}
const throws = (fn) => { try { fn(); return null } catch (error) { return error } }
const hash = (key) => [...key].reduce((sum, char) => sum + char.charCodeAt(0), 0)

const warnings = []
const originalWarn = console.warn
console.warn = (...args) => warnings.push(args.join(' '))
const warningsFor = (key) => warnings.filter((message) => message.endsWith(`: ${key}`)).length

// crit 1: exports e tipos
const source = readFileSync(MODULE_PATH, 'utf8')
check('crit 1: exporta os 5 valores', ['AVATAR_COLORS', 'AVATAR_SHAPES', 'AVATAR_PROFILES', 'resolveAvatarProfile', 'renderAvatarArt'].every((name) => name in mod), Object.keys(mod))
check('crit 1: exporta os 4 tipos', ['AvatarShapeId', 'AvatarExpression', 'AvatarColor', 'AvatarShape', 'AvatarProfile'].every((name) => new RegExp(`export (type|interface) ${name}\\b`).test(source)))
check('ciclo: o único import é `import type` de ./identityFamilies', source.match(/^import .*$/gm)?.join('|') === "import type { IdentityPaleta } from './identityFamilies'", source.match(/^import .*$/gm))

// crit 2 e formas de falha de dados
const ids = AVATAR_PROFILES.map((profile) => profile.id)
check(`crit 2: ${EXPECTED_PROFILE_COUNT} perfis com ids únicos`, ids.length === EXPECTED_PROFILE_COUNT && new Set(ids).size === ids.length, ids)
check('contrato: ids de perfis, formas e cores em [a-z0-9-]', [...ids, ...AVATAR_SHAPES.map((s) => s.id), ...AVATAR_COLORS.map((c) => c.id)].every((id) => ID_PATTERN.test(id)))
check('cores: id único, base e shade hexadecimais e paleta válida em todas', AVATAR_COLORS.length === 8 && new Set(AVATAR_COLORS.map((c) => c.id)).size === 8 && AVATAR_COLORS.every((c) => /^#[0-9a-f]{6}$/.test(c.base) && /^#[0-9a-f]{6}$/.test(c.shade) && PALETAS.includes(c.paleta)), AVATAR_COLORS)
const rendered = AVATAR_PROFILES.map((profile) => ({ profile, error: throws(() => renderAvatarArt(profile)) }))
check('crit 2: todos os 12 perfis são renderizáveis (renderAvatarArt não lança)', rendered.every((entry) => entry.error === null), rendered.filter((e) => e.error).map((e) => e.profile.id))
check('crit 2: resolveAvatarProfile devolve cada perfil por id, sem aviso', AVATAR_PROFILES.every((profile) => resolveAvatarProfile(profile.id) === profile) && warnings.length === 0, warnings)

// crit 3: resolução
check('crit 3: "Lume " e " LUME " resolvem para lume (trim e minúsculas), sem aviso', resolveAvatarProfile('Lume ').id === 'lume' && resolveAvatarProfile(' LUME ').id === 'lume' && warnings.length === 0, warnings)
for (const id of ['ember', 'zzz']) {
  const expected = AVATAR_PROFILES[hash(id) % EXPECTED_PROFILE_COUNT]
  const first = resolveAvatarProfile(id)
  check(`crit 3: "${id}" cai no perfil por hash (${expected.id}), o mesmo em chamadas repetidas, com 1 aviso só`, first === expected && resolveAvatarProfile(id) === first && resolveAvatarProfile(` ${id.toUpperCase()} `) === first && warningsFor(id) === 1, { got: first.id, warnings: warningsFor(id) })
}
for (const id of ['', '   ', 'lu me']) {
  const outcome = throws(() => resolveAvatarProfile(id))
  const profile = outcome === null ? resolveAvatarProfile(id) : null
  check(`falha: id ${JSON.stringify(id)} não lança e devolve o perfil por hash`, outcome === null && profile === AVATAR_PROFILES[hash(id.trim().toLowerCase()) % EXPECTED_PROFILE_COUNT], { outcome: String(outcome), profile: profile?.id })
}
check('falha: aviso de "" é emitido uma vez com o texto do contrato', warnings.includes('Perfil de avatar inválido ou ausente: ') && warningsFor('') === 1, warnings.filter((m) => m.endsWith(': ')))

// perfis forçados (mutação local do array exportado, retirada no fim)
const forcedColor = { id: 'forcado-cor', nome: 'x', forma: 'gota', cor: 'inexistente', expressao: 'feliz' }
const forcedFace = { id: 'forcado-face', nome: 'x', forma: 'cristal-losango', cor: 'azul', expressao: 'curioso' }
AVATAR_PROFILES.push(forcedColor, forcedFace)
// O módulo usa AVATAR_PROFILES.length no módulo do fallback: com os forçados incluídos o índice muda, então o esperado é recalculado.
for (const forced of [forcedColor, forcedFace]) {
  const outcome = throws(() => resolveAvatarProfile(forced.id))
  const got = outcome === null ? resolveAvatarProfile(forced.id) : null
  const expected = AVATAR_PROFILES[hash(forced.id) % AVATAR_PROFILES.length]
  check(`falha: perfil forçado ${forced.id} (${forced.cor}/${forced.forma}+${forced.expressao}) não lança, avisa 1 vez e cai no fallback`, outcome === null && got === expected && got !== forced && warningsFor(forced.id) === 1, { outcome: String(outcome), got: got?.id, warnings: warningsFor(forced.id) })
  check(`contrato: renderAvatarArt(${forced.id}) lança "Perfil de avatar inconsistente: ${forced.id}"`, throws(() => renderAvatarArt(forced))?.message === `Perfil de avatar inconsistente: ${forced.id}`, String(throws(() => renderAvatarArt(forced))))
}
AVATAR_PROFILES.length = EXPECTED_PROFILE_COUNT
check('forma inexistente em perfil solto: renderAvatarArt lança com o id', throws(() => renderAvatarArt({ id: 'sem-forma', nome: 'x', forma: 'nada', cor: 'azul', expressao: 'feliz' }))?.message === 'Perfil de avatar inconsistente: sem-forma')

// crit 4 e arte
const lume = resolveAvatarProfile('lume')
const lumeArt = renderAvatarArt(lume)
const lumeColor = AVATAR_COLORS.find((color) => color.id === lume.cor)
check('crit 4: renderAvatarArt da gota contém "M32 5 C 26 16" e a cor base e a shade do perfil', lumeArt.includes(GOTA_BODY_FRAGMENT) && lumeArt.includes(`fill="${lumeColor.base}"`) && lumeArt.includes(`fill="${lumeColor.shade}"`), lumeArt.slice(0, 120))
const identityArts = new Map(IDENTITY_FAMILIES.flatMap((family) => family.concepts).map((concept) => [concept.art, concept.id]))
const matches = AVATAR_PROFILES.filter((profile) => profile.id.split('-').length === 1).map((profile) => ({ id: profile.id, concept: identityArts.get(renderAvatarArt(profile)) ?? null }))
check('arte: os 6 perfis-base (lume, ambar, vesper, quarzo, onix, selene) geram arte idêntica, caractere a caractere, à de um conceito de identityFamilies.ts (arte do protótipo já em uso)', matches.length === 6 && matches.every((entry) => entry.concept !== null), matches)
const gota = AVATAR_SHAPES.find((shape) => shape.id === 'gota')
check('arte: face "focado" da gota idêntica à da nota', gota.faces.focado === FOCADO_FACE, gota.faces.focado)
const sameBody = (shapeId, baseId, extraId) => {
  const shape = AVATAR_SHAPES.find((s) => s.id === shapeId)
  const [base, extra] = [baseId, extraId].map((id) => AVATAR_COLORS.find((c) => c.id === id))
  return shape.body(extra) === shape.body(base).replaceAll(base.base, extra.base).replaceAll(base.shade, extra.shade)
}
check('arte: as variações de cor (amarelo, vermelho, rosa, verde-água, ônix) só trocam base e shade da arte da forma', sameBody('gota', 'laranja', 'amarelo') && sameBody('gota', 'azul', 'vermelho') && sameBody('cristal-losango', 'roxo', 'onix') && sameBody('cristal-prisma', 'rosa', 'amarelo'))
check('mapa: perfis-extra usam forma, cor e expressão do contrato (ambar-ouro gota/amarelo/curioso; onix-negro losango/onix/feliz)', (() => { const a = resolveAvatarProfile('ambar-ouro'); const o = resolveAvatarProfile('onix-negro'); return a.forma === 'gota' && a.cor === 'amarelo' && a.expressao === 'curioso' && o.forma === 'cristal-losango' && o.cor === 'onix' && o.expressao === 'feliz' })())

console.warn = originalWarn
console.log(failures === 0 ? 'RESULTADO: PASSOU' : `RESULTADO: FALHOU (${failures})`)
process.exit(failures === 0 ? 0 : 1)
