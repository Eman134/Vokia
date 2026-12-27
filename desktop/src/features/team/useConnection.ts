import { ref } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import {
  checkConnection,
  listenConnectionChanges,
  listenTeamEvents,
  type UnlistenFn,
} from './teamApi'
import { useDecisions } from '../decisions/useDecisions'
import { dispatchVokiaEvent, onEventGroup } from './eventRegistry'
import { registerEventHandlers } from './eventHandlers'
import { fetchDbProblem, type DbProblem } from '../projects/projectsApi'
import { createOfflineGraceController } from './offlineGrace'
import { useFeed } from './useFeed'
import { useRoster } from './useRoster'

const CONNECTIVITY_POLL_INTERVAL_MS = 15000

export const useConnection = defineStore('connection', () => {
  const ready = ref(false)
  const startupError = ref<string | null>(null)
  const online = ref(true)
  const checking = ref(false)
  const roster = useRoster()
  const feed = useFeed()
  let offlineSignals = 0
  let unlisten: UnlistenFn | null = null
  let unregisterHandlers: (() => void) | null = null
  let startRun = 0
  let stopListeningConnection: (() => void) | null = null
  let pollTimer: ReturnType<typeof setInterval> | null = null
  let pendingCheck: Promise<boolean> | null = null
  const grace = createOfflineGraceController({
    checkReachable: async () => {
      const signalsAtStart = offlineSignals
      const reachable = await checkConnection()
      return reachable && signalsAtStart === offlineSignals
    },
    onOnlineChange: (nextOnline) => {
      online.value = nextOnline
    },
  })

  function refreshConnection(): Promise<boolean> {
    if (pendingCheck === null) {
      const offlineSignalsAtStart = offlineSignals
      pendingCheck = checkConnection()
        .then((reachable) => {
          const stillOnline = reachable && offlineSignalsAtStart === offlineSignals
          if (stillOnline) {
            grace.markOnline()
          } else {
            grace.markPotentiallyOffline()
          }
          return stillOnline
        })
        .finally(() => {
          pendingCheck = null
        })
    }
    return pendingCheck
  }

  async function confirmOnline(): Promise<boolean> {
    checking.value = true
    try {
      return await refreshConnection()
    } finally {
      checking.value = false
    }
  }

  // Nunca lança: uma falha da própria consulta vai ao feed e vale como "sem problema de banco" para quem chama.
  async function checkDbProblem(): Promise<DbProblem | null> {
    try {
      return await fetchDbProblem()
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
      return null
    }
  }

  // Com banco indisponível, o motivo do banco é a mensagem única: restoreHistory (CLI ok) ou reportDbProblem (CLI com problema).
  async function loadRoster(): Promise<void> {
    try {
      await roster.load()
    } catch (error) {
      if ((await checkDbProblem()) === null) {
        feed.feed.push({ type: 'error', message: String(error) })
      }
    }
  }

  // Falso quando um stop() chegou durante a espera: a escuta recém-aberta já não tem dono.
  async function listenEvents(run: number): Promise<boolean> {
    unregisterHandlers = onEventGroup(registerEventHandlers)
    const cancel = await listenTeamEvents(dispatchVokiaEvent)
    if (run !== startRun) {
      cancel()
      return false
    }
    unlisten = cancel
    return true
  }

  async function start(): Promise<void> {
    const run = ++startRun
    try {
      await loadRoster()
      await feed.restoreHistory()
      if (run !== startRun || !(await listenEvents(run))) return
      await useDecisions().restore()
      if (run !== startRun) return
      stopListeningConnection = listenConnectionChanges(
        () => void refreshConnection(),
        () => {
          offlineSignals += 1
          grace.markPotentiallyOffline()
        },
      )
      void refreshConnection()
      pollTimer = setInterval(() => void refreshConnection(), CONNECTIVITY_POLL_INTERVAL_MS)
      ready.value = true
    } catch (error) {
      startupError.value = t('team.connection.startupError', { error: String(error) })
    }
  }

  function stop(): void {
    startRun += 1
    unregisterHandlers?.()
    unregisterHandlers = null
    unlisten?.()
    unlisten = null
    stopListeningConnection?.()
    stopListeningConnection = null
    useDecisions().stop()
    if (pollTimer !== null) {
      clearInterval(pollTimer)
      pollTimer = null
    }
    grace.dispose()
  }

  return {
    ready,
    startupError,
    online,
    checking,
    refreshConnection,
    confirmOnline,
    start,
    stop,
  }
})
