<script setup lang="ts">
import { onMounted, onUnmounted, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { agentName } from './agents'
import AgentPortrait from './AgentPortrait.vue'
import { PORTRAIT_SIZES } from './portraitArt'
import { useRequests } from './useRequests'
import {
  QUEUE_DOWN,
  QUEUE_EDIT,
  QUEUE_POPOVER_TITLE,
  QUEUE_REMOVE,
  QUEUE_UP,
} from './queueCopy'
import QueueItemEditor from './QueueItemEditor.vue'
import UiButton from '../../ui/UiButton.vue'

const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const requests = useRequests()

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
  <div class="absolute bottom-full right-0 pb-2">
    <div class="w-80 max-w-[calc(100vw-2rem)] rounded-md border border-line bg-surface p-1.5 shadow-paper">
      <p class="px-2 py-1.5 text-caption text-muted">{{ QUEUE_POPOVER_TITLE }}</p>
      <ol :aria-label="QUEUE_POPOVER_TITLE" class="flex flex-col gap-1">
        <li v-for="(request, index) in requests.projectQueue" :key="request.id" class="rounded-md px-2 py-1.5">
          <span class="flex items-center gap-1.5 text-caption font-semibold text-ink">
            <AgentPortrait :who="request.target ?? request.to" :size="PORTRAIT_SIZES.mention" />
            {{ agentName(request.target ?? request.to) }}
          </span>
          <QueueItemEditor v-if="request.editing" :request="request" />
          <template v-else>
            <p class="wrap-break-word line-clamp-2 whitespace-pre-wrap text-label text-muted">{{ request.text }}</p>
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
                :aria-label="`${QUEUE_UP} pedido para ${agentName(request.to)}`"
                @press="requests.moveQueued(request.id, 'up')"
              >
                {{ QUEUE_UP }}
              </UiButton>
              <UiButton
                variant="quiet"
                size="sm"
                :disabled="index === requests.projectQueue.length - 1"
                :aria-label="`${QUEUE_DOWN} pedido para ${agentName(request.to)}`"
                @press="requests.moveQueued(request.id, 'down')"
              >
                {{ QUEUE_DOWN }}
              </UiButton>
              <UiButton
                variant="quiet"
                size="sm"
                :aria-label="`${QUEUE_EDIT} pedido para ${agentName(request.to)}`"
                @press="requests.startEdit(request.id)"
              >
                {{ QUEUE_EDIT }}
              </UiButton>
              <UiButton
                variant="quiet"
                size="sm"
                :aria-label="`${QUEUE_REMOVE} pedido para ${agentName(request.to)}`"
                @press="requests.removeQueued(request.id)"
              >
                {{ QUEUE_REMOVE }}
              </UiButton>
            </div>
          </template>
        </li>
      </ol>
    </div>
  </div>
</template>
