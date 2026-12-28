<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { agentName } from './agents'
import AgentPortrait from './AgentPortrait.vue'
import { PORTRAIT_SIZES } from './portraitArt'
import { useRequests } from './useRequests'
import QueueItemEditor from './QueueItemEditor.vue'
import UiButton from '../../ui/UiButton.vue'
import { useAnchoredPopover } from '../../ui/useAnchoredPopover'
import { withoutPrototypeTargets } from './message/prototypeRequestBlock'
import { withoutVoiceCall } from './message/voiceCallBlock'

const props = defineProps<{ anchor?: HTMLElement | null }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const requests = useRequests()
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
    <div class="w-80 max-w-[calc(100vw-2rem)] rounded-md border border-line bg-surface p-1.5 shadow-paper">
      <p class="px-2 py-1.5 text-caption text-muted">{{ t('team.queue.popoverTitle') }}</p>
      <ol :aria-label="t('team.queue.popoverTitle')" class="flex flex-col gap-1">
        <li v-for="(request, index) in requests.projectQueue" :key="request.id" class="rounded-md px-2 py-1.5">
          <span class="flex items-center gap-1.5 text-caption font-semibold text-ink">
            <AgentPortrait :who="request.target ?? request.to" :size="PORTRAIT_SIZES.mention" />
            {{ agentName(request.target ?? request.to) }}
          </span>
          <QueueItemEditor v-if="request.editing" :request="request" />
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
              <UiButton
                variant="quiet"
                size="sm"
                :disabled="index === 0"
                :aria-label="t('team.queue.upAria', { name: agentName(request.to) })"
                @press="requests.moveQueued(request.id, 'up')"
              >
                {{ t('team.queue.up') }}
              </UiButton>
              <UiButton
                variant="quiet"
                size="sm"
                :disabled="index === requests.projectQueue.length - 1"
                :aria-label="t('team.queue.downAria', { name: agentName(request.to) })"
                @press="requests.moveQueued(request.id, 'down')"
              >
                {{ t('team.queue.down') }}
              </UiButton>
              <UiButton
                variant="quiet"
                size="sm"
                :aria-label="t('team.queue.editAria', { name: agentName(request.to) })"
                @press="requests.startEdit(request.id)"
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
