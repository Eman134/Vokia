<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { saveLinearApiKey } from './issueSyncApi'

defineProps<{ configured: boolean; env: string }>()
const emit = defineEmits<{ changed: [] }>()

const INPUT_CLASSES = `h-8 min-w-0 flex-1 rounded-md border border-line bg-paper px-3 font-mono text-caption text-ink placeholder:text-muted ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const apiKey = ref('')
const saving = ref(false)
const error = ref<string | null>(null)

async function submit(key: string): Promise<void> {
  saving.value = true
  error.value = null
  try {
    await saveLinearApiKey(key)
    apiKey.value = ''
    emit('changed')
  } catch (failure) {
    error.value = failure instanceof Error ? failure.message : String(failure)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div class="flex flex-col gap-1.5" data-testid="linear-key-field">
    <p class="text-caption text-muted">
      {{ t(configured ? 'backlog.linearKey.configured' : 'backlog.linearKey.missing') }}
    </p>
    <form class="flex gap-2" @submit.prevent="apiKey.trim() && submit(apiKey)">
      <input
        v-model="apiKey"
        type="password"
        autocomplete="off"
        spellcheck="false"
        :placeholder="t('backlog.linearKey.placeholder')"
        :aria-label="t('backlog.linearKey.label')"
        :class="INPUT_CLASSES"
        data-testid="linear-key-input"
      />
      <UiButton variant="primary" size="sm" :disabled="saving || !apiKey.trim()" data-testid="linear-key-save" @press="submit(apiKey)">
        {{ t('backlog.linearKey.save') }}
      </UiButton>
      <UiButton v-if="configured" variant="quiet" size="sm" :disabled="saving" data-testid="linear-key-remove" @press="submit('')">
        {{ t('backlog.linearKey.remove') }}
      </UiButton>
    </form>
    <p class="text-tiny text-muted">{{ t('backlog.linearKey.where', { env }) }}</p>
    <p v-if="error" class="text-tiny text-danger" role="alert">{{ error }}</p>
  </div>
</template>
