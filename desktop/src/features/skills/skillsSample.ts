import { t } from '../../i18n'

export const SKILLS_TITLE = t('nav.skills')
export const SKILL_FROM_MEMORY_LABEL = t('skills.fromMemoryLabel')
export const SKILL_MATRIX_TITLE = t('skills.matrixTitle')
export const SKILL_MATRIX_SKILL_HEADER = t('skills.matrixSkillHeader')

export interface SkillSample {
  name: string
  readonly description: string
  featured?: boolean
  origin?: string
  fromMemory?: boolean
  tags?: readonly string[]
  readonly boundTo?: string
}

export const SKILL_SAMPLES: readonly SkillSample[] = [
  {
    name: 'Superpowers',
    origin: 'obra/superpowers',
    get description() {
      return t('skills.samples.superpowersDesc')
    },
    featured: true,
    tags: [
      'brainstorm',
      'write-plan',
      'execute-plan',
      'test-driven-development',
      'systematic-debugging',
      'verification-before-completion',
    ],
  },
  {
    name: 'shadcn/ui',
    origin: 'shadcn/skills',
    get description() {
      return t('skills.samples.shadcnDesc')
    },
    get boundTo() {
      return t('skills.samples.shadcnBoundTo')
    },
  },
  {
    name: 'pix-loja-online',
    get description() {
      return t('skills.samples.pixDesc')
    },
    fromMemory: true,
    get boundTo() {
      return t('skills.samples.pixBoundTo')
    },
  },
]

export interface SkillMatrixOccupation {
  who: string
  readonly title: string
}

export const SKILL_MATRIX_OCCUPATIONS: readonly SkillMatrixOccupation[] = [
  { who: 'ember', get title() { return t('skills.occupations.ember') } },
  { who: 'davi', get title() { return t('skills.occupations.davi') } },
  { who: 'nina', get title() { return t('skills.occupations.nina') } },
  { who: 'leo', get title() { return t('skills.occupations.leo') } },
  { who: 'teo', get title() { return t('skills.occupations.teo') } },
  { who: 'rui', get title() { return t('skills.occupations.rui') } },
]

export interface SkillMatrixRow {
  name: string
  uses: readonly boolean[]
}

export const SKILL_MATRIX_ROWS: readonly SkillMatrixRow[] = [
  { name: 'brainstorm', uses: [true, false, false, false, false, true] },
  { name: 'write-plan / execute-plan', uses: [true, false, false, false, false, false] },
  { name: 'test-driven-development', uses: [false, true, true, true, true, false] },
  { name: 'systematic-debugging', uses: [false, true, true, true, true, false] },
  { name: 'verification-before-completion', uses: [true, true, true, true, true, true] },
  { name: 'shadcn/ui', uses: [false, true, false, false, false, false] },
  { name: 'pix-loja-online', uses: [false, false, true, true, true, false] },
]
