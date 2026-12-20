<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { CODE_DRAWER_WIDTH_REM } from './prototypeLayout'
import { defaultHtmlTemplate, type PrototypeFrame } from './prototypeTypes'

const props = defineProps<{ frame: PrototypeFrame; saving: boolean }>()
const emit = defineEmits<{ save: [draft: { title: string; html: string }]; close: [] }>()

const { t } = useI18n()
const title = ref('')
const html = ref('')

watch(
  () => props.frame.id,
  () => {
    title.value = props.frame.title
    html.value = props.frame.html ?? defaultHtmlTemplate(props.frame.title)
  },
  { immediate: true },
)
</script>

<template>
  <aside class="flex shrink-0 flex-col border-l border-line bg-surface" :style="{ width: `${CODE_DRAWER_WIDTH_REM}rem` }" data-testid="prototype-code-drawer" @keydown.escape.stop="emit('close')">
    <div class="flex items-center justify-between gap-2 border-b border-line px-3 py-2">
      <span class="text-caption font-semibold text-ink">{{ t('prototype.codeDrawerTitle') }}</span>
      <div class="flex items-center gap-1.5">
        <UiButton variant="primary" size="sm" :disabled="saving" data-testid="prototype-save-code" @press="emit('save', { title: title.trim() || frame.title, html })">
          {{ t('prototype.saveCode') }}
        </UiButton>
        <button
          type="button"
          class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
          :aria-label="t('common.close')"
          @click="emit('close')"
        >
          ×
        </button>
      </div>
    </div>
    <div class="border-b border-line px-3 py-2">
      <label class="flex flex-col gap-1 text-tiny text-muted">
        <span>{{ t('prototype.frameTitleLabel') }}</span>
        <input v-model="title" type="text" class="rounded-sm border border-line bg-surface-2 px-2 py-1 text-caption text-ink outline-none focus:border-accent" />
      </label>
    </div>
    <textarea v-model="html" spellcheck="false" class="min-h-0 flex-1 resize-none bg-surface-2 p-3 font-mono text-[12px] leading-relaxed text-ink outline-none" />
  </aside>
</template>
