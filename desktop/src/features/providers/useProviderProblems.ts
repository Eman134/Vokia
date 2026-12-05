import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { useRoster } from '../team/useRoster'
import { recheckCli } from '../team/teamApi'
import { useProviders } from './useProviders'
import type { ProviderWithStatus } from './providersApi'

export type ProviderProblemKind = 'missing' | 'signedOut'

export interface ProviderProblem {
  id: string
  label: string
  kind: ProviderProblemKind
  command: string | null
  details: string | null
}

function problemKind(provider: ProviderWithStatus): ProviderProblemKind | null {
  if (provider.connectionStatus === 'missing') return 'missing'
  if (provider.connectionStatus === 'signed-out') return 'signedOut'
  return null
}

// Vale para qualquer provedor que algum agente use (Claude, Codex, OpenCode, Antigravity...): o estado vem do diagnóstico do próprio provedor.
export const useProviderProblems = defineStore('providerProblems', () => {
  const providers = useProviders()
  const roster = useRoster()
  const checking = ref(false)
  const stillBroken = ref(false)
  const dismissed = ref(false)

  const problems = computed<ProviderProblem[]>(() => {
    const inUse = new Set(roster.agents.map((agent) => agent.cli))
    return providers.providers.flatMap((provider) => {
      const kind = problemKind(provider)
      if (kind === null || provider.enabled === false || !inUse.has(provider.id)) return []
      const command = kind === 'missing' ? provider.installHint : provider.connectHint
      return [
        {
          id: provider.id,
          label: provider.label,
          kind,
          command: command ?? null,
          details: provider.statusDetail ?? null,
        },
      ]
    })
  })

  async function refresh(): Promise<void> {
    // A CLI padrão do app é localizada na partida; sem isto, instalar depois só valeria após reiniciar.
    await recheckCli()
    await providers.load()
  }

  async function recheck(): Promise<void> {
    checking.value = true
    try {
      await refresh()
      stillBroken.value = problems.value.length > 0
      dismissed.value = false
    } finally {
      checking.value = false
    }
  }

  return { problems, checking, stillBroken, dismissed, refresh, recheck }
})
