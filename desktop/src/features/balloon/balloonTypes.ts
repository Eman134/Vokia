import type { MascotLook } from '../brand/mascotArt'

export type BalloonKind = 'moment' | 'limit' | 'request' | 'error' | 'alert'
export type BalloonSource = 'conversa' | 'codigo' | 'chat' | 'grafo' | 'uso do plano'

export interface BalloonAction {
  id: string
  label: string
  primary?: boolean
  disabled?: boolean
  run?: () => string | void | Promise<string | void>
}

export interface BalloonItem {
  id: string
  kind: BalloonKind
  source: BalloonSource
  origin?: string
  title: string
  text?: string
  // Saída técnica (stack trace, JSON da CLI): fica recolhida atrás de "Ver detalhe técnico".
  details?: string
  mascot?: MascotLook
  // Quantas notificações de conversa este balão agrupa; ausente = 1.
  count?: number
  // Fica na tela até o usuário dispensar: nem o tempo nem o painel o tiram.
  sticky?: boolean
  actions: BalloonAction[]
}

export const MOMENT_TIMEOUT_MS = 8000
export const ALERT_TIMEOUT_MS = 5000
export const REQUEST_TIMEOUT_MS = 5000
export const CONFIRM_VISIBLE_MS = 2000
