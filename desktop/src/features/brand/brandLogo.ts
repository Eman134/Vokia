export const LOGO_VIEWBOX = 16

export const LOGO_SIZES = [64, 48, 32, 24, 20, 16] as const
export type LogoSize = (typeof LOGO_SIZES)[number]
export type LogoVariant = 'cheio' | 'contorno' | 'gota' | 'cor'
export type LogoTone = 'prod' | 'dev'

export type PixelLogoKind = 'v' | 'f' | 'g' | 'c' | 's'

export interface PixelLogoCell {
  x: number
  y: number
  kind: PixelLogoKind
  fillProd: string
  fillDev: string
  monoOpacity: number
  colorOpacity: number
}

export const PIXEL_LOGO_GRID = [
  '........s.......',
  '.......g........',
  '......ggf.......',
  '.vvv..gccf..vvv.',
  '.vvv..gccf..vvv.',
  '..vvv.ggff.vvv..',
  '..vvv..ff..vvv..',
  '...vvv....vvv...',
  '...vvv....vvv...',
  '....vvv..vvv....',
  '....vvvvvvvv....',
  '.....vvvvvv.....',
  '.....vvvvvv.....',
  '......vvvv......',
  '.......vv.......',
  '................',
] as const

export const PIXEL_DROP_GRID = [
  '.......dd.......',
  '......dddd......',
  '.....dddddd.....',
  '....dddddddd....',
  '...dddddddddd...',
  '..dddddddddddd..',
  '..dd..dddd..dd..',
  '.ddd..dddd..ddd.',
  '.dddd..dd..dddd.',
  '.dddd..dd..dddd.',
  '.ddddd....ddddd.',
  '..ddddd..ddddd..',
  '..dddddd.ddddd..',
  '...dddddddddd...',
  '....dddddddd....',
  '......dddd......',
] as const

const PROD_COLORS = {
  v0: '#f08a3c',
  v1: '#ea6c3e',
  v2: '#e25647',
  v3: '#cf403e',
  f: '#f08a3c',
  g: '#f6b24a',
  c: '#ffe08a',
} as const

const DEV_COLORS = {
  v0: '#5ab2ff',
  v1: '#4292f2',
  v2: '#2f6fe0',
  v3: '#2355bd',
  f: '#4aa3f0',
  g: '#7cc4ff',
  c: '#d6f0ff',
} as const

function colorFor(kind: PixelLogoKind, y: number, palette: typeof PROD_COLORS | typeof DEV_COLORS): string {
  if (kind === 'v') {
    if (y <= 5) return palette.v0
    if (y <= 9) return palette.v1
    if (y <= 12) return palette.v2
    return palette.v3
  }
  if (kind === 'f') return palette.f
  if (kind === 'g') return palette.g
  return palette.c
}

function monoOpacityFor(kind: PixelLogoKind): number {
  if (kind === 'c') return 0.66
  if (kind === 'g') return 0.84
  if (kind === 's') return 0.56
  if (kind === 'f') return 0.92
  return 1
}

export const PIXEL_LOGO_CELLS: readonly PixelLogoCell[] = PIXEL_LOGO_GRID.flatMap((row, y) =>
  [...row].flatMap((ch, x): PixelLogoCell[] => {
    if (ch === '.') return []
    const kind = ch as PixelLogoKind
    return [
      {
        x,
        y,
        kind,
        fillProd: colorFor(kind, y, PROD_COLORS),
        fillDev: colorFor(kind, y, DEV_COLORS),
        monoOpacity: monoOpacityFor(kind),
        colorOpacity: kind === 's' ? 0.86 : 1,
      },
    ]
  }),
)

export const PIXEL_DROP_CELLS: readonly { x: number; y: number }[] = PIXEL_DROP_GRID.flatMap((row, y) =>
  [...row].flatMap((ch, x) => (ch === 'd' ? [{ x, y }] : [])),
)

export const BRAND_GRADIENT = {
  v: { from: '#f08a3c', to: '#e0524a' },
  flame: { from: '#f08a3c', to: '#f6b24a' },
  core: '#ffe08a',
} as const

export const BRAND_DEV_GRADIENT = {
  v: { from: '#5ab2ff', to: '#2355bd' },
  flame: { from: '#4aa3f0', to: '#7cc4ff' },
  core: '#d6f0ff',
} as const
