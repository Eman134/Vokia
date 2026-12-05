import { t } from '../../i18n'
import type { IdentityPaleta } from './identityFamilies'

export type AvatarShapeId =
  | 'gota'
  | 'gota-alongada'
  | 'gota-dupla'
  | 'gota-folha'
  | 'gota-nuvem'
  | 'gota-chama'
  | 'gota-cristal'
  | 'gota-escudo'
  | 'gota-estrela'
  | 'gota-oculos'

export const BASE_AVATAR_EXPRESSIONS = ['feliz', 'curioso', 'focado', 'sonolento'] as const
export type BaseAvatarExpression = (typeof BASE_AVATAR_EXPRESSIONS)[number]
export type DynamicAvatarExpression = 'pensando' | 'atento' | 'preocupado' | 'comemorando'
export type AvatarExpression = BaseAvatarExpression | DynamicAvatarExpression

export const LEGACY_SHAPE_MAP: Readonly<Record<string, AvatarShapeId>> = {
  orbe: 'gota-nuvem',
  capsula: 'gota-alongada',
  escudo: 'gota-escudo',
  estrela: 'gota-estrela',
  'cristal-hexagono': 'gota-cristal',
  'cristal-losango': 'gota-cristal',
  'cristal-prisma': 'gota-cristal',
}

export function normalizeShapeId(forma: string): AvatarShapeId | undefined {
  if (AVATAR_SHAPES.some((shape) => shape.id === forma)) return forma as AvatarShapeId
  return LEGACY_SHAPE_MAP[forma]
}

export interface AvatarColor {
  id: string
  label: string
  base: string
  shade: string
  paleta: IdentityPaleta
}

export interface AvatarShape {
  id: AvatarShapeId
  label: string
  body: (color: AvatarColor) => string
  faces: Partial<Record<AvatarExpression, string>>
}

export interface AvatarProfile {
  id: string
  nome: string
  forma: AvatarShapeId
  cor: string
  expressao: AvatarExpression
}

export const AVATAR_COLORS: AvatarColor[] = [
  { id: 'azul', get label() { return t('identities.colors.azul') }, base: '#4f7cff', shade: '#2f56d6', paleta: 'fria' },
  { id: 'laranja', get label() { return t('identities.colors.laranja') }, base: '#f08a3c', shade: '#c8611c', paleta: 'quente' },
  { id: 'amarelo', get label() { return t('identities.colors.amarelo') }, base: '#e8b931', shade: '#b88c12', paleta: 'quente' },
  { id: 'vermelho', get label() { return t('identities.colors.vermelho') }, base: '#e0524a', shade: '#b0332c', paleta: 'quente' },
  { id: 'rosa', get label() { return t('identities.colors.rosa') }, base: '#e0609a', shade: '#b83d74', paleta: 'quente' },
  { id: 'roxo', get label() { return t('identities.colors.roxo') }, base: '#8b6cf0', shade: '#6345cc', paleta: 'fria' },
  { id: 'verde', get label() { return t('identities.colors.verde') }, base: '#43b05c', shade: '#2b8a41', paleta: 'fria' },
  { id: 'verde-agua', get label() { return t('identities.colors.verdeAgua') }, base: '#2bb3a8', shade: '#1a857c', paleta: 'fria' },
  { id: 'onix', get label() { return t('identities.colors.onix') }, base: '#2b2f4a', shade: '#1a1d33', paleta: 'neutra' },
]

function wrapFace(eyes: string, mouth: string): string {
  return `<g data-drop-part="eyes">${eyes}</g><g data-drop-part="mouth">${mouth}</g>`
}

const STANDARD_FACES: Record<AvatarExpression, string> = {
  feliz: `<g data-drop-part="face">${wrapFace(
    `<circle cx="25" cy="40" r="4.2" fill="#fff"></circle><circle cx="25" cy="40" r="2.1" fill="#1c1c21"></circle><circle cx="39" cy="40" r="4.2" fill="#fff"></circle><circle cx="39" cy="40" r="2.1" fill="#1c1c21"></circle>`,
    `<path d="M27 48 Q32 53 37 48" fill="none" stroke="#1c1c21" stroke-width="2" stroke-linecap="round"></path>`,
  )}</g>`,
  curioso: `<g data-drop-part="face">${wrapFace(
    `<circle cx="25" cy="40" r="4.8" fill="#fff"></circle><circle cx="26.4" cy="39" r="2.4" fill="#1c1c21"></circle><circle cx="39" cy="40" r="4.8" fill="#fff"></circle><circle cx="40.4" cy="39" r="2.4" fill="#1c1c21"></circle>`,
    `<circle cx="32" cy="49" r="2.2" fill="#1c1c21"></circle>`,
  )}</g>`,
  focado: `<g data-drop-part="face">${wrapFace(
    `<path d="M21 33 L28 34.5M43 33 L36 34.5" stroke="#1c1c21" stroke-width="2" stroke-linecap="round"></path><circle cx="25" cy="40" r="4.2" fill="#fff"></circle><circle cx="25" cy="41.2" r="2.1" fill="#1c1c21"></circle><circle cx="39" cy="40" r="4.2" fill="#fff"></circle><circle cx="39" cy="41.2" r="2.1" fill="#1c1c21"></circle>`,
    `<path d="M28 49 H36" stroke="#1c1c21" stroke-width="2" stroke-linecap="round"></path>`,
  )}</g>`,
  sonolento: `<g data-drop-part="face">${wrapFace(
    `<path d="M20.8 40 Q25 43.78 29.2 40" fill="none" stroke="#1c1c21" stroke-width="2" stroke-linecap="round"></path><path d="M34.8 40 Q39 43.78 43.2 40" fill="none" stroke="#1c1c21" stroke-width="2" stroke-linecap="round"></path>`,
    `<path d="M29 49 Q32 51 35 49" fill="none" stroke="#1c1c21" stroke-width="1.8" stroke-linecap="round"></path>`,
  )}</g>`,
  pensando: `<g data-drop-part="face">${wrapFace(
    `<path d="M21 33.5 L28 34" stroke="#1c1c21" stroke-width="1.8" stroke-linecap="round"></path><path d="M36 32.5 Q39.5 31 43 33" fill="none" stroke="#1c1c21" stroke-width="1.8" stroke-linecap="round"></path><circle cx="25" cy="40" r="4.3" fill="#fff"></circle><circle cx="26.4" cy="38.8" r="2.1" fill="#1c1c21"></circle><circle cx="39" cy="40" r="4.3" fill="#fff"></circle><circle cx="40.4" cy="38.8" r="2.1" fill="#1c1c21"></circle>`,
    `<path d="M28.5 49.5 Q31 48 33.5 49.5 T37 49" fill="none" stroke="#1c1c21" stroke-width="1.8" stroke-linecap="round"></path>`,
  )}</g>`,
  atento: `<g data-drop-part="face">${wrapFace(
    `<path d="M21.5 32.5 Q25 30.5 28.5 32.5" fill="none" stroke="#1c1c21" stroke-width="1.8" stroke-linecap="round"></path><path d="M35.5 32.5 Q39 30.5 42.5 32.5" fill="none" stroke="#1c1c21" stroke-width="1.8" stroke-linecap="round"></path><circle cx="25" cy="40" r="4.9" fill="#fff"></circle><circle cx="25" cy="40" r="2.4" fill="#1c1c21"></circle><circle cx="25.9" cy="39.1" r="0.8" fill="#fff"></circle><circle cx="39" cy="40" r="4.9" fill="#fff"></circle><circle cx="39" cy="40" r="2.4" fill="#1c1c21"></circle><circle cx="39.9" cy="39.1" r="0.8" fill="#fff"></circle>`,
    `<ellipse cx="32" cy="49.2" rx="2.4" ry="1.8" fill="#1c1c21"></ellipse>`,
  )}</g>`,
  preocupado: `<g data-drop-part="face">${wrapFace(
    `<path d="M21 34.5 L28 32" stroke="#1c1c21" stroke-width="1.9" stroke-linecap="round"></path><path d="M43 34.5 L36 32" stroke="#1c1c21" stroke-width="1.9" stroke-linecap="round"></path><circle cx="25" cy="40.5" r="4.3" fill="#fff"></circle><circle cx="25" cy="41.2" r="2.1" fill="#1c1c21"></circle><circle cx="39" cy="40.5" r="4.3" fill="#fff"></circle><circle cx="39" cy="41.2" r="2.1" fill="#1c1c21"></circle>`,
    `<path d="M27.5 50.5 Q32 47 36.5 50.5" fill="none" stroke="#1c1c21" stroke-width="1.9" stroke-linecap="round"></path>`,
  )}</g>`,
  comemorando: `<g data-drop-part="face">${wrapFace(
    `<path d="M21 40.5 Q25 35.5 29 40.5" fill="none" stroke="#1c1c21" stroke-width="2.2" stroke-linecap="round"></path><path d="M35 40.5 Q39 35.5 43 40.5" fill="none" stroke="#1c1c21" stroke-width="2.2" stroke-linecap="round"></path>`,
    `<path d="M26.5 47.5 Q32 54.5 37.5 47.5 Z" fill="#1c1c21"></path>`,
  )}</g>`,
}

function shiftedFaces(dy: number): Record<AvatarExpression, string> {
  return Object.fromEntries(
    Object.entries(STANDARD_FACES).map(([expression, svg]) => [
      expression,
      svg.replace('<g data-drop-part="face">', `<g data-drop-part="face" transform="translate(0 ${dy})">`),
    ]),
  ) as Record<AvatarExpression, string>
}

function dropParts(parts: { shadow: string; body: string; shine: string; extra?: string }): string {
  return (
    `<g data-drop-part="shadow">${parts.shadow}</g>` +
    `<g data-drop-part="body">${parts.body}</g>` +
    `<g data-drop-part="shine">${parts.shine}</g>` +
    (parts.extra ? `<g data-drop-part="extra">${parts.extra}</g>` : '')
  )
}

export const AVATAR_SHAPES: AvatarShape[] = [
  {
    id: 'gota',
    get label() { return t('identities.shapes.gota') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="58" rx="14" ry="2.5" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M32 5 C 26 16, 12 28, 12 39 a20 19 0 0 0 40 0 C 52 28, 38 16, 32 5 Z" fill="${color.base}"></path><path d="M32 5 C 38 16, 52 28, 52 39 a20 19 0 0 1 -20 19 C 44 52, 47 40, 32 5 Z" fill="${color.shade}" opacity=".45"></path>`,
        shine: `<ellipse cx="22" cy="30" rx="3" ry="5" fill="#fff" opacity=".55" transform="rotate(25 22 30)"></ellipse>`,
      }),
    faces: STANDARD_FACES,
  },
  {
    id: 'gota-alongada',
    get label() { return t('identities.shapes.gotaAlongada') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="59" rx="12" ry="2.2" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M32 3 C 28 16, 16 29, 16 42 a16 16 0 0 0 32 0 C 48 29, 36 16, 32 3 Z" fill="${color.base}"></path><path d="M32 3 C 36 16, 48 29, 48 42 a16 16 0 0 1 -16 16 C 42 52, 44 38, 32 3 Z" fill="${color.shade}" opacity=".45"></path>`,
        shine: `<ellipse cx="23.5" cy="31" rx="2.4" ry="5.5" fill="#fff" opacity=".5" transform="rotate(18 23.5 31)"></ellipse>`,
      }),
    faces: shiftedFaces(2),
  },
  {
    id: 'gota-dupla',
    get label() { return t('identities.shapes.gotaDupla') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="58" rx="15" ry="2.5" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M23 7 C 20 16, 11 26, 11 38 a21 20 0 0 0 42 0 C 53 26, 44 16, 41 7 C 38 14, 35 17, 32 17 C 29 17, 26 14, 23 7 Z" fill="${color.base}"></path><path d="M41 7 C 44 16, 53 26, 53 38 a21 20 0 0 1 -21 20 C 44 52, 48 38, 41 7 Z" fill="${color.shade}" opacity=".42"></path>`,
        shine: `<ellipse cx="20.5" cy="31" rx="2.8" ry="4.6" fill="#fff" opacity=".5" transform="rotate(22 20.5 31)"></ellipse>`,
      }),
    faces: shiftedFaces(1),
  },
  {
    id: 'gota-folha',
    get label() { return t('identities.shapes.gotaFolha') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="58" rx="14" ry="2.4" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M42 5 C 24 11, 11 24, 12 39 a20 19 0 0 0 40 0 C 52 24, 48 13, 42 5 Z" fill="${color.base}"></path><path d="M42 5 C 48 13, 52 24, 52 39 a20 19 0 0 1 -20 19 C 45 50, 48 34, 42 5 Z" fill="${color.shade}" opacity=".45"></path>`,
        shine: `<ellipse cx="22" cy="28" rx="3.2" ry="5" fill="#fff" opacity=".5" transform="rotate(32 22 28)"></ellipse>`,
      }),
    faces: STANDARD_FACES,
  },
  {
    id: 'gota-nuvem',
    get label() { return t('identities.shapes.gotaNuvem') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="58" rx="16" ry="2.5" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M32 10 C 26 17, 9 25, 10 40 C 10 51, 19 58, 32 58 C 45 58, 54 51, 54 40 C 55 25, 38 17, 32 10 Z" fill="${color.base}"></path><path d="M32 10 C 38 17, 55 25, 54 40 C 54 51, 45 58, 32 58 C 44 53, 48 42, 32 10 Z" fill="${color.shade}" opacity=".42"></path>`,
        shine: `<ellipse cx="20" cy="31" rx="3.4" ry="4.8" fill="#fff" opacity=".52" transform="rotate(28 20 31)"></ellipse>`,
      }),
    faces: shiftedFaces(1),
  },
  {
    id: 'gota-chama',
    get label() { return t('identities.shapes.gotaChama') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="60" rx="14" ry="2.5" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M32 13 C 26 23, 14 33, 14 44 a18 17 0 0 0 36 0 C 50 33, 38 23, 32 13 Z" fill="${color.base}" stroke="${color.shade}" stroke-width="1.2" stroke-linejoin="round"></path><path d="M32 13 C 38 23, 50 33, 50 44 a18 17 0 0 1 -18 17 C 42 55, 46 45, 32 13 Z" fill="${color.shade}" opacity=".45"></path>`,
        shine: `<ellipse cx="21.5" cy="38" rx="2.6" ry="4.4" fill="#fff" opacity=".55" transform="rotate(25 21.5 38)"></ellipse>`,
        extra: `<path d="M32 2 C 36.5 7.5, 43 11.5, 42.5 20 C 42.2 25, 38.4 27.6, 35.6 24.6 C 34.2 23.1, 33.8 20.8, 32 16.5 C 30.2 20.8, 28.6 23.4, 28.4 26.2 C 28.1 29.6, 23.4 30.2, 22.4 26 C 21 19.4, 27.4 11.2, 32 2 Z" fill="#ffb13b" stroke="#c8611c" stroke-width=".9" stroke-linejoin="round"></path><path d="M32 9.5 C 34.2 12.6, 36.8 14.6, 36.4 19.6 C 36.1 22.6, 33.8 23.2, 32.6 21.2 C 31.8 19.8, 31.1 18.2, 30.6 16.8 C 29.6 19.2, 28.3 21.2, 28.3 23.6 C 27.1 24.7, 25.9 23.8, 25.9 22.4 C 25.9 18.4, 28.8 14.8, 32 9.5 Z" fill="#ffe27a"></path>`,
      }),
    faces: shiftedFaces(5),
  },
  {
    id: 'gota-oculos',
    get label() { return t('identities.shapes.gotaOculos') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="58" rx="14" ry="2.5" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M32 5 C 26 16, 12 28, 12 39 a20 19 0 0 0 40 0 C 52 28, 38 16, 32 5 Z" fill="${color.base}"></path><path d="M32 5 C 38 16, 52 28, 52 39 a20 19 0 0 1 -20 19 C 44 52, 47 40, 32 5 Z" fill="${color.shade}" opacity=".45"></path>`,
        shine: `<ellipse cx="22" cy="28" rx="3" ry="4.4" fill="#fff" opacity=".55" transform="rotate(25 22 28)"></ellipse>`,
        extra: `<circle cx="25" cy="40" r="6.6" fill="#fff" fill-opacity=".18" stroke="#1c1c21" stroke-width="1.7"></circle><circle cx="39" cy="40" r="6.6" fill="#fff" fill-opacity=".18" stroke="#1c1c21" stroke-width="1.7"></circle><path d="M31.6 40 H32.4" stroke="#1c1c21" stroke-width="1.7" stroke-linecap="round"></path><path d="M18.4 39.4 L13.5 37.6M45.6 39.4 L50.5 37.6" stroke="#1c1c21" stroke-width="1.5" stroke-linecap="round"></path>`,
      }),
    faces: STANDARD_FACES,
  },
  {
    id: 'gota-cristal',
    get label() { return t('identities.shapes.gotaCristal') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="58" rx="14" ry="2.4" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M32 5 C 25 16, 12 28, 12 39 a20 19 0 0 0 40 0 C 52 28, 39 16, 32 5 Z" fill="${color.base}"></path><path d="M32 5 L 44 28 L 32 58 C 44 52, 52 44, 52 39 C 52 28, 39 16, 32 5 Z" fill="${color.shade}" opacity=".45"></path>`,
        shine: `<path d="M32 6 L 21 26 L 32 22 Z" fill="#fff" opacity=".38"></path><ellipse cx="22" cy="31" rx="2.5" ry="4.2" fill="#fff" opacity=".48" transform="rotate(24 22 31)"></ellipse>`,
        extra: `<path d="M32 7 V22 M21 26 L32 22 L43 26" fill="none" stroke="#fff" stroke-opacity=".45" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round"></path>`,
      }),
    faces: STANDARD_FACES,
  },
  {
    id: 'gota-escudo',
    get label() { return t('identities.shapes.gotaEscudo') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="59" rx="13" ry="2.3" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M32 5 C 25 14, 12 23, 12 36 C 12 49, 21 57, 32 58 C 43 57, 52 49, 52 36 C 52 23, 39 14, 32 5 Z" fill="${color.base}"></path><path d="M32 5 C 39 14, 52 23, 52 36 C 52 49, 43 57, 32 58 C 42 52, 46 39, 32 5 Z" fill="${color.shade}" opacity=".44"></path>`,
        shine: `<ellipse cx="21.5" cy="28" rx="2.8" ry="4.6" fill="#fff" opacity=".5" transform="rotate(26 21.5 28)"></ellipse>`,
        extra: `<path d="M22 20 Q32 16 42 20" fill="none" stroke="#fff" stroke-opacity=".45" stroke-width="1.4" stroke-linecap="round"></path>`,
      }),
    faces: shiftedFaces(1),
  },
  {
    id: 'gota-estrela',
    get label() { return t('identities.shapes.gotaEstrela') },
    body: (color) =>
      dropParts({
        shadow: `<ellipse cx="32" cy="58" rx="14" ry="2.4" fill="#1c1c21" opacity=".12"></ellipse>`,
        body: `<path d="M32 6 C 26 17, 12 28, 12 39 a20 19 0 0 0 40 0 C 52 28, 38 17, 32 6 Z" fill="${color.base}"></path><path d="M32 6 C 38 17, 52 28, 52 39 a20 19 0 0 1 -20 19 C 44 52, 47 40, 32 6 Z" fill="${color.shade}" opacity=".44"></path>`,
        shine: `<ellipse cx="21.5" cy="31" rx="2.8" ry="4.5" fill="#fff" opacity=".52" transform="rotate(25 21.5 31)"></ellipse>`,
        extra: `<path d="M32 14 L33.8 18.2 L38 20 L33.8 21.8 L32 26 L30.2 21.8 L26 20 L30.2 18.2 Z" fill="#fff" opacity=".78"></path>`,
      }),
    faces: shiftedFaces(2),
  },
]

// A ordem define o fallback por hash: reordenar muda o avatar de ids sem perfil.
export const AVATAR_PROFILES: AvatarProfile[] = [
  { id: 'lume', nome: 'Lume', forma: 'gota', cor: 'azul', expressao: 'feliz' },
  { id: 'ambar', nome: 'Âmbar', forma: 'gota', cor: 'laranja', expressao: 'curioso' },
  { id: 'vesper', nome: 'Vésper', forma: 'gota', cor: 'roxo', expressao: 'sonolento' },
  { id: 'quarzo', nome: 'Quarzo', forma: 'gota-cristal', cor: 'verde-agua', expressao: 'feliz' },
  { id: 'onix', nome: 'Ônix', forma: 'gota-cristal', cor: 'roxo', expressao: 'feliz' },
  { id: 'selene', nome: 'Selene', forma: 'gota-cristal', cor: 'rosa', expressao: 'feliz' },
  { id: 'ambar-ouro', nome: 'Âmbar ouro', forma: 'gota', cor: 'amarelo', expressao: 'curioso' },
  { id: 'ambar-rubi', nome: 'Âmbar rubi', forma: 'gota', cor: 'vermelho', expressao: 'curioso' },
  { id: 'ambar-rosa', nome: 'Âmbar rosa', forma: 'gota', cor: 'rosa', expressao: 'curioso' },
  { id: 'vesper-agua', nome: 'Vésper água', forma: 'gota', cor: 'verde-agua', expressao: 'sonolento' },
  { id: 'onix-negro', nome: 'Ônix negro', forma: 'gota-cristal', cor: 'onix', expressao: 'feliz' },
  { id: 'selene-ouro', nome: 'Selene ouro', forma: 'gota-cristal', cor: 'amarelo', expressao: 'feliz' },
  { id: 'ember', nome: 'Ember', forma: 'gota-chama', cor: 'vermelho', expressao: 'feliz' },
  { id: 'cobalto-fino', nome: 'Cobalto fino', forma: 'gota-alongada', cor: 'azul', expressao: 'focado' },
  { id: 'coroa-sol', nome: 'Coroa sol', forma: 'gota-dupla', cor: 'laranja', expressao: 'feliz' },
  { id: 'folha-jade', nome: 'Folha jade', forma: 'gota-folha', cor: 'verde-agua', expressao: 'curioso' },
  { id: 'nuvem-lavanda', nome: 'Nuvem lavanda', forma: 'gota-nuvem', cor: 'roxo', expressao: 'feliz' },
  { id: 'orbe-rubi', nome: 'Orbe rubi', forma: 'gota-nuvem', cor: 'vermelho', expressao: 'focado' },
  { id: 'capsula-rosa', nome: 'Cápsula rosa', forma: 'gota-alongada', cor: 'rosa', expressao: 'feliz' },
  { id: 'escudo-onix', nome: 'Escudo ônix', forma: 'gota-escudo', cor: 'onix', expressao: 'focado' },
  { id: 'estrela-ouro', nome: 'Estrela ouro', forma: 'gota-estrela', cor: 'amarelo', expressao: 'feliz' },
  { id: 'advisor', nome: 'Advisor', forma: 'gota-oculos', cor: 'verde', expressao: 'atento' },
]

const warnedIds = new Set<string>()

function hashAvatarId(key: string): number {
  let sum = 0
  for (let index = 0; index < key.length; index++) sum += key.charCodeAt(index)
  return sum
}

function findShape(id: AvatarShapeId): AvatarShape | undefined {
  return AVATAR_SHAPES.find((shape) => shape.id === id)
}

function findColor(id: string): AvatarColor | undefined {
  return AVATAR_COLORS.find((color) => color.id === id)
}

export function isRenderable(profile: AvatarProfile): boolean {
  return findColor(profile.cor) !== undefined && findShape(profile.forma)?.faces[profile.expressao] !== undefined
}

export function resolveAvatarProfile(id: string, userProfiles: readonly AvatarProfile[] = []): AvatarProfile {
  const key = id.trim().toLowerCase()
  const profile =
    AVATAR_PROFILES.find((candidate) => candidate.id === key) ?? userProfiles.find((candidate) => candidate.id === key)
  if (profile && isRenderable(profile)) return profile
  if (!warnedIds.has(key)) {
    warnedIds.add(key)
    console.warn(`Perfil de avatar inválido ou ausente: ${key}`)
  }
  return AVATAR_PROFILES[hashAvatarId(key) % AVATAR_PROFILES.length]
}

export function renderAvatarArt(profile: AvatarProfile): string {
  const shape = findShape(profile.forma)
  const color = findColor(profile.cor)
  const face = shape?.faces[profile.expressao]
  if (!shape || !color || face === undefined) throw new Error(`Perfil de avatar inconsistente: ${profile.id}`)
  return shape.body(color) + face
}
