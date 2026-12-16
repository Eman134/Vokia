<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import { downloadJson, exportedProfileJson } from './agentExport'
import type { SubpanelProps } from './subpanelTypes'

const COPIED_FEEDBACK_MS = 2000

const props = defineProps<SubpanelProps>()
const { t } = useI18n()
const json = computed(() => exportedProfileJson(props.agent))
const copied = ref(false)
const copyError = ref<string | null>(null)
let copiedTimer: ReturnType<typeof setTimeout> | null = null

function clearTimer(): void {
  if (copiedTimer !== null) clearTimeout(copiedTimer)
  copiedTimer = null
}

async function copy(): Promise<void> {
  copyError.value = null
  try {
    await navigator.clipboard.writeText(json.value)
  } catch (cause) {
    // A área de transferência pode recusar (permissão ou janela sem foco): o usuário ainda pode baixar o arquivo.
    copyError.value = t('agents.subpanel.copyFailed', { error: cause instanceof Error ? cause.message : String(cause) })
    return
  }
  copied.value = true
  clearTimer()
  copiedTimer = setTimeout(() => {
    copied.value = false
    copiedTimer = null
  }, COPIED_FEEDBACK_MS)
}

onUnmounted(clearTimer)
</script>

<template>
  <div class="flex flex-col gap-3">
    <p class="text-caption text-muted">{{ t('agents.subpanel.exportHint') }}</p>
    <pre class="max-h-56 overflow-auto rounded-md border border-line bg-surface-2 p-3 font-mono text-small text-ink">{{ json }}</pre>
    <p v-if="copyError" role="alert" class="text-caption text-danger">{{ copyError }}</p>
    <div class="flex justify-end gap-2">
      <UiButton variant="quiet" size="sm" @press="copy">{{ copied ? t('agents.subpanel.copied') : t('agents.subpanel.copyJson') }}</UiButton>
      <UiButton variant="primary" size="sm" @press="downloadJson(json, `${agent.id}-agent.json`)">{{ t('agents.subpanel.downloadJson') }}</UiButton>
    </div>
  </div>
</template>
