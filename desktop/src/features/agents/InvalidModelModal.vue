<script setup lang="ts">
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const props = defineProps<{
  open: boolean
  errorMessage: string
  agentId?: string
}>()

const emit = defineEmits<{
  close: []
  applied: [model: string]
}>()

const selectedModel = ref('')
const saving = ref(false)
const saveError = ref('')

const parsedModels = computed<string[]>(() => {
  const marker = 'Available models:'
  const idx = props.errorMessage.indexOf(marker)
  if (idx === -1) return []
  const raw = props.errorMessage.slice(idx + marker.length).trim()
  // Separa nomes como "Gemini 4 Neon (High) Gemini 4 Carbon (Medium) ..."
  const matches = raw.match(/[A-Z][A-Za-z0-9.\s]+?\([^)]+\)/g)
  return matches ? matches.map((m) => m.trim()) : []
})

async function applyModel(): Promise<void> {
  if (!selectedModel.value) return
  saving.value = true
  saveError.value = ''
  try {
    await invoke('set_temporary_override', {
      agent: props.agentId || 'gitta',
      cli: 'antigravity',
      model: selectedModel.value,
    })
    emit('applied', selectedModel.value)
    emit('close')
  } catch (err) {
    saveError.value = String(err)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
    role="dialog"
    aria-modal="true"
  >
    <div class="w-full max-w-md rounded-lg border border-line bg-paper p-5 shadow-xl">
      <h3 class="text-base font-semibold text-ink">
        {{ $t('invalidModel.modalTitle', 'Selecionar novo modelo válido') }}
      </h3>
      <p class="mt-1 text-xs text-muted">
        {{ $t('invalidModel.modalDesc', 'Escolha um dos modelos disponíveis no provedor para continuar o pedido.') }}
      </p>

      <div class="mt-4">
        <select
          v-model="selectedModel"
          class="w-full rounded-md border border-line bg-surface px-3 py-2 text-sm text-ink outline-none"
        >
          <option value="" disabled>
            {{ $t('invalidModel.selectPlaceholder', 'Selecione um modelo...') }}
          </option>
          <option v-for="m in parsedModels" :key="m" :value="m">
            {{ m }}
          </option>
        </select>
      </div>

      <p v-if="saveError" class="mt-2 text-xs text-danger">{{ saveError }}</p>

      <div class="mt-5 flex justify-end gap-2">
        <button
          type="button"
          class="cursor-pointer rounded-md border border-line px-3 py-1.5 text-xs text-ink hover:bg-surface-2"
          @click="emit('close')"
        >
          {{ $t('common.cancel', 'Cancelar') }}
        </button>
        <button
          type="button"
          :disabled="!selectedModel || saving"
          class="cursor-pointer rounded-md bg-accent px-3 py-1.5 text-xs font-medium text-white disabled:opacity-50"
          @click="applyModel"
        >
          {{ saving ? '...' : $t('invalidModel.applyAndContinue', 'Aplicar e continuar') }}
        </button>
      </div>
    </div>
  </div>
</template>
