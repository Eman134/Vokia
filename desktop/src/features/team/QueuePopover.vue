<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import { useProjects } from '../projects/useProjects'
import { agentName } from './agents'
import AgentPortrait from './AgentPortrait.vue'
import { PORTRAIT_SIZES } from './portraitArt'
import { useFeed } from './useFeed'
import { requestMatchesScreen } from './useQueueItems'
import { useRequests, type QueuedRequest } from './useRequests'
import QueueItemEditor from './QueueItemEditor.vue'
import QueueMoveButtons from './QueueMoveButtons.vue'
import UiButton from '../../ui/UiButton.vue'
import { useAnchoredPopover } from '../../ui/useAnchoredPopover'
import { withoutPrototypeTargets } from './message/prototypeRequestBlock'
import { withoutVoiceCall } from './message/voiceCallBlock'

const props = defineProps<{ anchor?: HTMLElement | null }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const navigation = useNavigation()
const feed = useFeed()
const projects = useProjects()
const requests = useRequests()

function editsInComposer(request: QueuedRequest): boolean {
  return navigation.conversationOpen && requestMatchesScreen(request, feed.screen, projects.selected?.id)
}

function editFromPopover(request: QueuedRequest): void {
  if (requests.startEdit(request.id) && editsInComposer(request)) {
    emit('close')
  }
}
const popover = ref<HTMLElement>()
const anchored = useAnchoredPopover({
  anchor: () => props.anchor,
  panel: popover,
  active: () => true,
  placement: () => 'up',
  align: () => 'right',
  gap: 8,
  estimatedWidth: 320,
})

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && !event.defaultPrevented) {
    emit('close')
  }
}

watch(
  () => requests.projectQueue.length,
  (length) => {
    if (length === 0) {
      emit('close')
    }
  },
  { immediate: true },
)

onMounted(() => window.addEventListener('keydown', onKeydown))
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <div ref="popover" class="fixed z-50" :style="anchored.style.value">
    <div class="flex max-h-[min(28rem,calc(100vh-6rem))] w-80 max-w-[calc(100vw-2rem)] flex-col rounded-md border border-line bg-surface p-1.5 shadow-paper">
      <p class="shrink-0 px-2 py-1.5 text-caption text-muted">{{ t('team.queue.popoverTitle') }}</p>
      <ol :aria-label="t('team.queue.popoverTitle')" class="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto">
        <li v-for="(request, index) in requests.projectQueue" :key="request.id" class="rounded-md px-2 py-1.5">
          <span class="flex items-center gap-1.5 text-caption font-semibold text-ink">
            <AgentPortrait :who="request.target ?? request.to" :size="PORTRAIT_SIZES.mention" />
            {{ agentName(request.target ?? request.to) }}
          </span>
          <QueueItemEditor
            v-if="request.editing && !editsInComposer(request)"
            :text="request.text"
            :allow-empty="request.attachments.length > 0"
            @save="requests.saveEdit(request.id, $event)"
            @cancel="requests.cancelEdit(request.id)"
          />
          <template v-else>
            <p class="wrap-break-word line-clamp-2 whitespace-pre-wrap text-label text-muted">{{ withoutPrototypeTargets(withoutVoiceCall(request.text)) }}</p>
            <div class="mt-1 flex flex-wrap gap-1">
              <UiButton
                variant="primary"
                size="sm"
                :title="t('team.queue.sendNowHint', { name: agentName(request.target ?? request.to) })"
                @press="requests.sendNow(request.id)"
              >
                {{ t('team.queue.sendNow') }}
              </UiButton>
              <QueueMoveButtons
                :can-up="index > 0"
                :can-down="index < requests.projectQueue.length - 1"
                :target-name="agentName(request.to)"
                @move="requests.moveQueued(request.id, $event, 'project')"
              />
              <UiButton
                variant="quiet"
                size="sm"
                :aria-label="t('team.queue.editAria', { name: agentName(request.to) })"
                @press="editFromPopover(request)"
              >
                {{ t('team.queue.edit') }}
              </UiButton>
              <UiButton
                variant="quiet"
                size="sm"
                :aria-label="t('team.queue.removeAria', { name: agentName(request.to) })"
                @press="requests.removeQueued(request.id)"
              >
                {{ t('team.queue.remove') }}
              </UiButton>
            </div>
          </template>
        </li>
      </ol>
    </div>
  </div>
  </Teleport>
</template>
