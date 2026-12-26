<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import { useProjects } from '../projects/useProjects'
import type { InterruptedRun } from '../team/teamApi'
import { useRoster } from '../team/useRoster'
import type { EphemeralRuntimeTurn } from '../workHub/ephemeral/ephemeralApi'
import { useEphemeral } from '../workHub/ephemeral/useEphemeral'
import { useAgentControl } from './useAgentControl'
import { useInterruptedRuns } from './useInterruptedRuns'

const { t } = useI18n()
const interrupted = useInterruptedRuns()
const ephemeral = useEphemeral()
const navigation = useNavigation()
const roster = useRoster()
const projects = useProjects()
const control = useAgentControl()

const ephemeralTurns = computed<EphemeralRuntimeTurn[]>(() => Object.values(ephemeral.interruptedByRoom))
const totalCount = computed(() => interrupted.runs.length + ephemeralTurns.value.length)

function agentName(agentId: string | null | undefined): string {
  if (!agentId) return ''
  return roster.profileOf(agentId)?.name ?? agentId
}

function projectName(projectId: number): string {
  return projects.projects.find((project) => project.id === projectId)?.name ?? ''
}

function roomTitle(roomId: string): string {
  return ephemeral.rooms.find((room) => room.id === roomId)?.title || t('workHub.newThread')
}

function isPausedRun(run: InterruptedRun): boolean {
  return control.isPaused(run.agent, run.projectId)
}

function resumeRoom(turn: EphemeralRuntimeTurn): void {
  navigation.openRoom(turn.roomId)
  void ephemeral.resumeInterrupted(turn.roomId)
}
</script>

<template>
  <details
    v-if="totalCount > 0"
    open
    class="flex flex-col gap-2 rounded-md border border-line bg-surface px-3 py-2"
    data-testid="interrupted-runs"
  >
    <summary class="cursor-pointer text-label font-semibold text-ink">
      {{ t('panel.interruptedTitle') }} {{ totalCount }}
    </summary>
    <p class="text-caption text-muted">{{ t('panel.interruptedNote') }}</p>
    <ul class="flex flex-col gap-2">
      <li
        v-for="run in interrupted.runs"
        :key="`orch-${run.id}`"
        class="flex flex-col gap-1.5"
        :data-testid="`interrupted-run-${run.id}`"
      >
        <span class="text-caption text-muted">{{ agentName(run.agent) }} · {{ projectName(run.projectId) }}</span>
        <span class="wrap-break-word line-clamp-2 text-label text-ink">{{ run.request }}</span>
        <span class="flex gap-1.5">
          <UiButton
            v-if="run.leader"
            variant="primary"
            size="sm"
            :disabled="isPausedRun(run)"
            data-testid="interrupted-resume-leader"
            @press="interrupted.resume(run)"
          >
            {{ t('panel.resumeLeader') }}
          </UiButton>
          <UiButton
            v-else
            variant="approve"
            size="sm"
            :disabled="isPausedRun(run)"
            data-testid="interrupted-resume"
            @press="interrupted.resume(run)"
          >
            {{ t('panel.resume') }}
          </UiButton>
          <UiConfirm
            :label="t('panel.discard')"
            :message="t('panel.discardMessage')"
            :confirm-label="t('panel.discardConfirm')"
            data-testid="interrupted-discard"
            @confirm="interrupted.discard(run)"
          />
        </span>
      </li>

      <li
        v-for="turn in ephemeralTurns"
        :key="`room-${turn.roomId}`"
        class="flex flex-col gap-1.5"
        :data-testid="`interrupted-room-${turn.roomId}`"
      >
        <button
          type="button"
          class="cursor-pointer text-left text-caption text-muted transition-colors hover:text-ink"
          @click="navigation.openRoom(turn.roomId)"
        >
          {{ agentName(turn.agentId || turn.providerId) }} · {{ roomTitle(turn.roomId) }}
        </button>
        <span class="wrap-break-word line-clamp-2 text-label text-ink">{{ turn.text }}</span>
        <span class="flex gap-1.5">
          <UiButton
            variant="approve"
            size="sm"
            data-testid="interrupted-room-resume"
            @press="resumeRoom(turn)"
          >
            {{ t('panel.resume') }}
          </UiButton>
          <UiConfirm
            :label="t('panel.discard')"
            :message="t('panel.discardMessage')"
            :confirm-label="t('panel.discardConfirm')"
            data-testid="interrupted-room-discard"
            @confirm="void ephemeral.discardInterrupted(turn.roomId)"
          />
        </span>
      </li>
    </ul>
  </details>
</template>
