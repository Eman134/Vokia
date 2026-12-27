<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { roomExecutionTarget } from '../permissions/executionTarget'
import { useExecutionMode } from '../permissions/useExecutionMode'
import { DEFAULT_RECIPIENT } from '../team/agents'
import { useFeed } from '../team/useFeed'
import { useRequests, type RunResult } from '../team/useRequests'
import { useRoster } from '../team/useRoster'
import { roomTurnTarget } from '../workHub/ephemeral/roomTurnTarget'
import { submitRoomTurn } from '../workHub/ephemeral/submitRoomTurn'
import { useWorkHub } from '../workHub/useWorkHub'
import type { TourTrialDestination } from './tourSteps'

type TrialStatus = 'idle' | 'running' | 'done' | 'error'

const props = defineProps<{ destination: TourTrialDestination; prompt: string }>()

const { t } = useI18n()
const feed = useFeed()
const requests = useRequests()
const roster = useRoster()
const workHub = useWorkHub()
const executionMode = useExecutionMode()
const status = ref<TrialStatus>('idle')
const running = computed(() => status.value === 'running')
const statusText = computed(() =>
  running.value ? t(`onboarding.tour.trial.status.running.${props.destination}`) : t(`onboarding.tour.trial.status.${status.value}`),
)

function settle(result: RunResult): void {
  status.value = result === 'finished' ? 'done' : 'error'
}

async function sendToGeneral(): Promise<void> {
  // A resposta chega no #geral: quem estava em outra tela precisa vê-la.
  feed.showScreen({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })
  const sent = await requests.send(props.prompt, DEFAULT_RECIPIENT, { onSettled: settle })
  if (!sent) status.value = 'error'
}

// Usa o projeto, o agente e o modelo já escolhidos no campo da tela inicial.
async function sendToNewThread(): Promise<void> {
  const room = workHub.draftRoom
  const finished = await submitRoomTurn({
    room,
    text: props.prompt,
    target: roomTurnTarget(props.prompt, room, roster),
    options: { cwdOverride: null, executionMode: executionMode.modeForTarget(roomExecutionTarget(room.id, room.projectId)) },
  })
  status.value = finished ? 'done' : 'error'
}

async function run(): Promise<void> {
  if (running.value) return
  status.value = 'running'
  await (props.destination === 'thread' ? sendToNewThread() : sendToGeneral())
}
</script>

<template>
  <div class="flex flex-col gap-2 rounded-md bg-surface-2 p-3" data-testid="guided-tour-trial">
    <p class="text-caption leading-relaxed text-ink">“{{ prompt }}”</p>
    <div class="flex items-center gap-2.5">
      <UiButton variant="approve" size="sm" :disabled="running" data-testid="guided-tour-trial-run" @press="run">
        {{ running ? t('onboarding.tour.trial.running') : t('onboarding.tour.trial.run') }}
      </UiButton>
      <p v-if="status !== 'idle'" role="status" class="min-w-0 text-caption" :class="status === 'error' ? 'text-danger' : 'text-muted'">
        {{ statusText }}
      </p>
    </div>
  </div>
</template>
