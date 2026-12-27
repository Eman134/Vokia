<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useEphemeral } from '../workHub/ephemeral/useEphemeral'
import { formatStalledDuration, type StalledCommandInfo } from './stalledTask'
import { useFeed } from './useFeed'
import { useRequests } from './useRequests'
import { useRoster } from './useRoster'

const props = defineProps<{
  info: StalledCommandInfo
  projectId: number | null
  roomId?: string
  agent: string | null
  itemId?: string | null
  testId?: string
}>()

const { t } = useI18n()
const ephemeral = useEphemeral()
const feed = useFeed()
const requests = useRequests()
const roster = useRoster()
const checking = ref(false)

const formattedTime = computed(() => formatStalledDuration(props.info.elapsedMs))
const label = computed(() =>
  checking.value ? t('console.stalledChecking') : t('console.stalled', { time: formattedTime.value }),
)
const tooltip = computed(() =>
  t('console.stalledTitle', {
    time: formattedTime.value,
    command: props.info.commandLabel,
  }),
)

async function checkStalled(): Promise<void> {
  if (checking.value) return
  const command = props.info.commandLabel.trim()
  const question = command
    ? t('console.stalledBtwQuestion', { command, time: formattedTime.value })
    : t('console.stalledBtwQuestionGeneric', { time: formattedTime.value })

  checking.value = true
  try {
    if (props.roomId) {
      const profile = props.agent ? roster.profileOf(props.agent) : undefined
      const text = profile ? `@${profile.name} ${question}` : question
      await ephemeral.sendDirectNow(props.roomId, text)
      return
    }
    const channelId =
      !props.itemId && feed.screen.kind === 'channel' && typeof feed.screen.channel === 'number'
        ? feed.screen.channel
        : undefined
    await requests.send(question, props.agent, {
      projectId: props.projectId ?? undefined,
      channelId,
      itemId: props.itemId ?? undefined,
      force: 'now',
    })
  } finally {
    checking.value = false
  }
}
</script>

<template>
  <button
    type="button"
    :disabled="checking"
    :title="tooltip"
    :aria-label="tooltip"
    :data-testid="testId"
    :class="[
      'inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-sm border border-warn/40 bg-warn/15 px-1.5 py-0.5 font-mono text-tiny font-semibold text-warn transition-[background-color,border-color,transform] duration-150 enabled:hover:border-warn/70 enabled:hover:bg-warn/25 enabled:active:translate-y-px disabled:cursor-not-allowed disabled:opacity-60 motion-reduce:transition-none',
      INK_FOCUS_CLASSES,
    ]"
    @click.stop="void checkStalled()"
  >
    {{ label }}
  </button>
</template>
