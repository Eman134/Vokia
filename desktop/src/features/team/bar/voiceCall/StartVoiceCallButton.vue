<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { PhoneCall } from 'lucide-vue-next'
import UiButton from '../../../../ui/UiButton.vue'
import { useNavigation } from '../../../../shell/useNavigation'
import { GENERAL_CHANNEL_ID } from '../../../channels/channelRouting'
import { useChannels } from '../../../channels/useChannels'
import { useProjects } from '../../../projects/useProjects'
import { usePrototypeEditor } from '../../../prototype/usePrototypeEditor'
import { screenDestination } from '../../screenRecipient'
import { useFeed } from '../../useFeed'
import { useRoster } from '../../useRoster'
import { useThreads } from '../../useThreads'
import { useVoiceCallStore } from './useVoiceCallStore'

defineProps<{ disabled?: boolean }>()

const { t } = useI18n()
const call = useVoiceCallStore()
const editor = usePrototypeEditor()
const projects = useProjects()
const navigation = useNavigation()
const feed = useFeed()
const channels = useChannels()
const roster = useRoster()
const threads = useThreads()

const label = computed(() => t(editor.barTarget?.assignee ? 'voiceCall.start' : 'voiceCall.noAgent'))

function start(): void {
  const bar = editor.barTarget
  const projectId = projects.selected?.id
  if (!bar?.assignee || projectId === undefined) return
  const destination = screenDestination(
    navigation.conversationOpen,
    feed.screen,
    channels.channels,
    roster.agents.map((profile) => profile.id),
    null,
    threads.screenAssignee,
  )
  call.start({
    agent: bar.assignee,
    documentId: bar.documentId,
    title: bar.title,
    projectId,
    channelId: destination.channelId ?? GENERAL_CHANNEL_ID,
  })
}
</script>

<template>
  <UiButton
    v-if="editor.barTarget"
    variant="quiet"
    size="sm"
    class="size-6.5 shrink-0 !px-0 text-muted hover:text-ink"
    :aria-label="label"
    :title="label"
    :disabled="disabled || !editor.barTarget.assignee"
    data-testid="voice-call-start"
    @press="start"
  >
    <PhoneCall class="size-3.5" aria-hidden="true" />
  </UiButton>
</template>
