<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const props = defineProps<{
  layerId: string
  tag: string
  x: number
  y: number
  defaultAssignee: string
  assignees: string[]
}>()

const emit = defineEmits<{
  submit: [payload: { prompt: string; assignee: string }]
  close: []
}>()

const { t } = useI18n()
const promptText = ref('')
const assignee = ref(props.defaultAssignee)
const inputRef = ref<HTMLInputElement>()

watch(
  () => props.defaultAssignee,
  (next) => {
    assignee.value = next
  },
)

watch(
  () => props.layerId,
  async () => {
    await nextTick()
    inputRef.value?.focus()
  },
)

function send(): void {
  const text = promptText.value.trim()
  if (!text) return
  emit('submit', { prompt: text, assignee: assignee.value })
  promptText.value = ''
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Enter') {
    event.preventDefault()
    send()
  } else if (event.key === 'Escape') {
    event.preventDefault()
    emit('close')
  }
}

onMounted(() => inputRef.value?.focus())
</script>

<template>
  <div
    data-testid="prototype-inline-edit-box"
    :style="{ left: `${x}px`, top: `${y}px` }"
    class="absolute z-25 flex w-80 max-w-[calc(100%-24px)] flex-col gap-2 rounded-md border-[1.5px] border-accent bg-surface p-2.5 text-ink shadow-bar"
    @click.stop
    @pointerdown.stop
  >
    <div class="flex items-center justify-between gap-2">
      <span class="truncate font-mono text-[11px] font-semibold text-accent">
        #{{ layerId }} · {{ tag }}
      </span>
      <div class="flex shrink-0 items-center gap-1">
        <label class="inline-flex items-center gap-1 rounded-full border border-line bg-surface-2 px-2 py-0.5 text-[11px] text-muted">
          <span aria-hidden="true">→</span>
          <select
            v-model="assignee"
            :aria-label="t('prototype.assigneeLabel')"
            class="cursor-pointer bg-transparent text-[11px] font-semibold text-ink focus:outline-none"
          >
            <option v-for="name in assignees" :key="name" :value="name">{{ name }}</option>
          </select>
        </label>
        <button
          type="button"
          class="grid size-5 cursor-pointer place-items-center rounded-xs text-muted hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :aria-label="t('common.close')"
          @click="emit('close')"
        >
          ×
        </button>
      </div>
    </div>

    <div class="flex items-center gap-1.5">
      <input
        ref="inputRef"
        v-model="promptText"
        type="text"
        data-testid="prototype-inline-input"
        :placeholder="t('prototype.editPlaceholder', { layer: `#${layerId}` })"
        class="h-8 min-w-0 flex-1 rounded-sm border border-line bg-paper px-2.5 text-caption text-ink placeholder:text-faint focus:border-accent focus:outline-none"
        @keydown="onKeydown"
      />
      <UiButton variant="primary" size="sm" :disabled="!promptText.trim()" data-testid="prototype-inline-send" @press="send">
        {{ t('prototype.sendEdit') }}
      </UiButton>
    </div>
  </div>
</template>
