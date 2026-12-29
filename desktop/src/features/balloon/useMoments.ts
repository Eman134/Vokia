import { onScopeDispose, ref } from 'vue'
import { defineStore } from 'pinia'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { t } from '../../i18n'
import { useNavigation } from '../../shell/useNavigation'
import type { MascotLook } from '../brand/mascotArt'
import { fetchSettings, MOMENTS_CONFIG_SETTING_KEY, saveSetting } from '../settings/settingsApi'
import { VOKIA_EVENT, type VokiaEvent } from '../team/events'
import type { BalloonSource } from './balloonTypes'
import { useBalloons } from './useBalloons'

export type MomentKind = 'memory' | 'graph' | 'decision' | 'skill' | 'conflict' | 'celebration'

export type MomentsPreferences = Record<MomentKind, boolean>

export interface MomentDefinition {
  kind: MomentKind
  label: string
  hint: string
  defaultEnabled: boolean
  mascot: MascotLook
  source: BalloonSource
}

export const MOMENT_DEFINITIONS: readonly MomentDefinition[] = [
  {
    kind: 'memory',
    get label() { return t('balloon.moments.memory.label') },
    get hint() { return t('balloon.moments.memory.hint') },
    defaultEnabled: true,
    mascot: 'piscando',
    source: 'conversa',
  },
  {
    kind: 'graph',
    get label() { return t('balloon.moments.graph.label') },
    get hint() { return t('balloon.moments.graph.hint') },
    defaultEnabled: true,
    mascot: 'animado',
    source: 'grafo',
  },
  {
    kind: 'decision',
    get label() { return t('balloon.moments.decision.label') },
    get hint() { return t('balloon.moments.decision.hint') },
    defaultEnabled: true,
    mascot: 'piscando',
    source: 'chat',
  },
  {
    kind: 'skill',
    get label() { return t('balloon.moments.skill.label') },
    get hint() { return t('balloon.moments.skill.hint') },
    defaultEnabled: true,
    mascot: 'animado',
    source: 'conversa',
  },
  {
    kind: 'conflict',
    get label() { return t('balloon.moments.conflict.label') },
    get hint() { return t('balloon.moments.conflict.hint') },
    defaultEnabled: true,
    mascot: 'precisa-de-voce',
    source: 'codigo',
  },
  {
    kind: 'celebration',
    get label() { return t('balloon.moments.celebration.label') },
    get hint() { return t('balloon.moments.celebration.hint') },
    defaultEnabled: true,
    mascot: 'feliz',
    source: 'conversa',
  },
]

const DEFAULT_PREFERENCES: MomentsPreferences = {
  memory: true,
  graph: true,
  decision: true,
  skill: true,
  conflict: true,
  celebration: true,
}

// Após 3 dispensas seguidas do mesmo tipo na sessão, o momento silencia automaticamente para evitar fadiga.
const ADAPTIVE_DISMISS_THRESHOLD = 3

export interface EmitMomentInput {
  kind: MomentKind
  dedupeKey: string
  title: string
  text: string
  actionLabel: string
  confirmText?: string
  onAccept: () => void | Promise<void>
}

export const useMoments = defineStore('moments', () => {
  const preferences = ref<MomentsPreferences>({ ...DEFAULT_PREFERENCES })
  const loaded = ref(false)
  const saveError = ref<string | null>(null)
  const celebrationBurstId = ref(0)
  const emittedKeys = new Set<string>()
  const consecutiveDismissals = new Map<MomentKind, number>()
  let unlisten: UnlistenFn | null = null
  let starting: Promise<void> | null = null
  let disposed = false
  let sessionToken = 0

  async function load(): Promise<void> {
    try {
      const settings = await fetchSettings()
      const raw = settings[MOMENTS_CONFIG_SETTING_KEY]
      if (raw) {
        const parsed = JSON.parse(raw) as Partial<Record<MomentKind, unknown>>
        const next: MomentsPreferences = { ...DEFAULT_PREFERENCES }
        for (const def of MOMENT_DEFINITIONS) {
          if (typeof parsed[def.kind] === 'boolean') {
            next[def.kind] = parsed[def.kind] as boolean
          }
        }
        preferences.value = next
      }
    } catch {
      // Mantém padrões quando ainda não há preferência salva.
    } finally {
      loaded.value = true
    }
  }

  async function setEnabled(kind: MomentKind, enabled: boolean): Promise<void> {
    const previous = preferences.value[kind]
    preferences.value = { ...preferences.value, [kind]: enabled }
    if (enabled) {
      consecutiveDismissals.delete(kind)
    }
    try {
      await saveSetting(MOMENTS_CONFIG_SETTING_KEY, JSON.stringify(preferences.value))
      saveError.value = null
    } catch (error) {
      preferences.value = { ...preferences.value, [kind]: previous }
      saveError.value = t('balloon.moments.saveError', { error: String(error) })
    }
  }

  function isKindActive(kind: MomentKind): boolean {
    if (!preferences.value[kind]) return false
    return (consecutiveDismissals.get(kind) ?? 0) < ADAPTIVE_DISMISS_THRESHOLD
  }

  function emitMoment(input: EmitMomentInput): boolean {
    if (!isKindActive(input.kind)) {
      return false
    }
    if (emittedKeys.has(input.dedupeKey)) {
      return false
    }
    emittedKeys.add(input.dedupeKey)

    const def = MOMENT_DEFINITIONS.find((entry) => entry.kind === input.kind)
    const balloons = useBalloons()
    balloons.enqueue({
      id: `moment:${input.kind}:${input.dedupeKey}`,
      kind: 'moment',
      source: def?.source ?? 'conversa',
      mascot: def?.mascot ?? 'animado',
      title: input.title,
      text: input.text,
      actions: [
        {
          id: 'accept',
          label: input.actionLabel,
          primary: true,
          run: async () => {
            consecutiveDismissals.set(input.kind, 0)
            await input.onAccept()
            return input.confirmText ?? t('balloon.moments.done')
          },
        },
        {
          id: 'later',
          label: t('balloon.moments.later'),
          run: () => {
            consecutiveDismissals.set(
              input.kind,
              (consecutiveDismissals.get(input.kind) ?? 0) + 1,
            )
          },
        },
      ],
    })
    return true
  }

  function celebrateTask(itemId: string, title: string): void {
    const navigation = useNavigation()
    if (navigation.page === 'backlog') {
      if (isKindActive('celebration')) {
        celebrationBurstId.value += 1
      }
      return
    }
    const shown = emitMoment({
      kind: 'celebration',
      dedupeKey: `task-done:${itemId}`,
      title: t('balloon.moments.celebration.title'),
      text: title,
      actionLabel: t('balloon.moments.viewInBacklog'),
      confirmText: t('balloon.moments.openedInBacklog'),
      onAccept: () => {
        navigation.goTo('backlog')
      },
    })
    if (shown) {
      celebrationBurstId.value += 1
    }
  }

  function handleEvent(event: VokiaEvent): void {
    const navigation = useNavigation()
    if (event.type === 'backlog-changed') {
      return
    }
    if (event.type === 'error' && event.message.toLowerCase().includes('conflit')) {
      emitMoment({
        kind: 'conflict',
        dedupeKey: `conflict:${event.message.slice(0, 60)}`,
        title: t('balloon.moments.conflict.title'),
        text: event.message,
        actionLabel: t('balloon.moments.conflict.action'),
        confirmText: t('balloon.moments.openedInBacklog'),
        onAccept: () => {
          navigation.goTo('backlog')
        },
      })
    }
  }

  async function start(): Promise<void> {
    if (disposed || unlisten !== null) return
    if (starting !== null) return starting
    const token = ++sessionToken
    const run = (async () => {
      if (!loaded.value) {
        await load()
      }
      if (disposed || token !== sessionToken || unlisten !== null) return
      const stopListening = await listen<VokiaEvent>(VOKIA_EVENT, ({ payload }) => {
        handleEvent(payload)
      })
      if (disposed || token !== sessionToken) {
        stopListening()
        return
      }
      unlisten = stopListening
    })()
    starting = run
    try {
      await run
    } finally {
      if (starting === run) starting = null
    }
  }

  function stop(): void {
    sessionToken += 1
    unlisten?.()
    unlisten = null
  }

  onScopeDispose(() => {
    disposed = true
    stop()
  })

  return {
    preferences,
    loaded,
    saveError,
    celebrationBurstId,
    load,
    setEnabled,
    isKindActive,
    emitMoment,
    celebrateTask,
    start,
    stop,
  }
})
