<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { DEFAULT_RECIPIENT } from '../team/agents'
import { useFeed } from '../team/useFeed'
import { useRequests, type RunResult } from '../team/useRequests'

type TrialStatus = 'idle' | 'running' | 'done' | 'error'

const { t } = useI18n()
const feed = useFeed()
const requests = useRequests()
const status = ref<TrialStatus>('idle')
const running = computed(() => status.value === 'running')

function settle(result: RunResult): void {
  status.value = result === 'finished' ? 'done' : 'error'
}

async function run(): Promise<void> {
  if (running.value) return
  status.value = 'running'
  // A resposta chega no #geral: quem estava em outra tela precisa vê-la.
  feed.showScreen({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })
  const sent = await requests.send(t('onboarding.tour.trial.prompt'), DEFAULT_RECIPIENT, { onSettled: settle })
  if (!sent) status.value = 'error'
}
</script>

<template>
  <div class="flex flex-col gap-2 rounded-md bg-surface-2 p-3" data-testid="guided-tour-trial">
    <p class="text-caption leading-relaxed text-ink">“{{ t('onboarding.tour.trial.prompt') }}”</p>
    <div class="flex items-center gap-2.5">
      <UiButton variant="approve" size="sm" :disabled="running" data-testid="guided-tour-trial-run" @press="run">
        {{ running ? t('onboarding.tour.trial.running') : t('onboarding.tour.trial.run') }}
      </UiButton>
      <p v-if="status !== 'idle'" role="status" class="min-w-0 text-caption" :class="status === 'error' ? 'text-danger' : 'text-muted'">
        {{ t(`onboarding.tour.trial.status.${status}`) }}
      </p>
    </div>
  </div>
</template>
