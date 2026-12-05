import { watch } from 'vue'
import { defineStore } from 'pinia'
import { invoke } from '@tauri-apps/api/core'
import { t } from '../../i18n'
import { useNavigation } from '../../shell/useNavigation'
import { listProviders } from '../providers/providersApi'
import { DEFAULT_RECIPIENT } from '../team/agents'
import { errorSummary } from '../team/errorSummary'
import { useFeed } from '../team/useFeed'
import { useRequests } from '../team/useRequests'
import { useRoster } from '../team/useRoster'
import { useProjects } from '../projects/useProjects'
import type { BalloonAction, BalloonItem } from './balloonTypes'
import { useBalloons } from './useBalloons'
import { buildWorktreeFixPrompt, FIX_LABEL, fixSentText, worktreeConflictName } from './worktreeConflictFix'

const ERROR_ID = (index: number) => `error:${index}`
const LIMIT_ERROR_TEXT = 'Limite esgotado'

function isInvalidModelError(message: string): boolean {
  const lower = message.toLowerCase()
  return lower.includes('invalid model selection') || lower.includes('is not recognized as a known model')
}

function extractInvalidModelName(message: string): string | null {
  const quoted = /--model\s+"([^"]+)"/i.exec(message)?.[1]
  if (quoted) return quoted
  return /model\s+([^\s]+)\s+is not recognized/i.exec(message)?.[1] ?? null
}

function extractTargetAgent(message: string): string | undefined {
  return /\[agent:([^\]]+)\]/i.exec(message)?.[1]?.trim() || undefined
}

function extractAvailableModelsFromError(message: string): string[] {
  const marker = 'Available models:'
  const idx = message.indexOf(marker)
  if (idx === -1) return []
  const raw = message.slice(idx + marker.length).trim()
  const matches = raw.match(/[A-Z][A-Za-z0-9.\s]+?\([^)]+\)/g)
  return matches ? matches.map((m) => m.trim()) : []
}

function buildErrorBalloon(index: number, message: string, fix: BalloonAction | undefined): BalloonItem {
  const { title, detail } = errorSummary(message)
  const dismiss: BalloonAction = { id: 'dismiss', label: t('balloon.dismiss'), primary: fix === undefined }
  return {
    id: ERROR_ID(index),
    kind: 'error',
    source: 'conversa',
    title,
    details: detail === '' ? undefined : detail,
    actions: fix ? [fix, dismiss] : [dismiss],
  }
}

export const useErrorNotices = defineStore('errorNotices', () => {
  const feed = useFeed()
  const balloons = useBalloons()
  const requests = useRequests()
  const projects = useProjects()
  const navigation = useNavigation()
  const roster = useRoster()
  const announced = new WeakSet<object>()
  let count = 0

  function fixFor(message: string): BalloonAction | undefined {
    const name = worktreeConflictName(message)
    if (name === undefined) return undefined
    return {
      id: 'fix',
      label: FIX_LABEL,
      primary: true,
      run: () => {
        void requests.send(buildWorktreeFixPrompt(name, message), DEFAULT_RECIPIENT, { projectId: projects.selected?.id })
        return fixSentText()
      },
    }
  }

  async function enqueueInvalidModelDecision(index: number, message: string): Promise<void> {
    const targetAgent = extractTargetAgent(message) ?? roster.agents[0]?.id ?? DEFAULT_RECIPIENT
    const agentLabel = roster.nameOf(targetAgent)
    const badModel = extractInvalidModelName(message)

    let nextCli = 'antigravity'
    let nextModel = extractAvailableModelsFromError(message)[0] ?? ''
    try {
      const providers = await listProviders()
      for (const provider of providers) {
        if (!provider.installed || provider.models.length === 0) continue
        const candidate = provider.models.find((m) => m !== badModel)
        if (candidate) {
          nextCli = provider.id
          nextModel = candidate
          break
        }
      }
    } catch {
      // Usa fallback da lista presente na mensagem do provedor.
    }

    const actions: BalloonAction[] = []
    if (nextModel) {
      actions.push({
        id: 'apply-valid-model',
        label: t('balloon.invalidModel.fixAction', { model: nextModel }),
        primary: true,
        run: async () => {
          await invoke('set_temporary_override', {
            agent: targetAgent,
            cli: nextCli,
            model: nextModel,
          })
          navigation.goTo('agentes')
          return t('balloon.invalidModel.updated', { model: nextModel })
        },
      })
    }
    actions.push({
      id: 'open-agents',
      label: t('balloon.invalidModel.openAgents'),
      primary: !nextModel,
      run: () => {
        navigation.goTo('agentes')
      },
    })
    actions.push({ id: 'dismiss', label: t('balloon.dismiss') })

    const detailText = badModel
      ? nextModel
        ? t('balloon.invalidModel.detailWithNext', { model: badModel, nextModel })
        : t('balloon.invalidModel.detail', { model: badModel })
      : t('balloon.invalidModel.detailFallback')

    balloons.enqueue({
      id: ERROR_ID(index),
      kind: 'error',
      source: 'conversa',
      mascot: 'precisa-de-voce',
      title: t('balloon.invalidModel.title', { agent: agentLabel }),
      text: detailText,
      actions,
    })
  }

  watch(
    () => feed.feed.length,
    () => {
      for (const entry of feed.feed) {
        if (entry.type !== 'error' || announced.has(entry)) continue
        announced.add(entry)
        if (entry.message === LIMIT_ERROR_TEXT) continue
        count += 1
        if (isInvalidModelError(entry.message)) {
          void enqueueInvalidModelDecision(count, entry.message)
          continue
        }
        balloons.enqueue(buildErrorBalloon(count, entry.message, fixFor(entry.message)))
      }
    },
  )
})
