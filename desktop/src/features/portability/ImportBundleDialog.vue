<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { AlertTriangle, CheckCircle2, FileJson, Upload } from 'lucide-vue-next'
import UiButton from '../../ui/UiButton.vue'
import UiModal from '../../ui/UiModal.vue'
import {
  applyImportBundle,
  previewImportBundle,
  type ImportConflictStrategy,
  type ImportPreview,
  type ImportResult,
} from './portabilityApi'

const props = defineProps<{
  open: boolean
  projectId: number
  title?: string
}>()

const emit = defineEmits<{
  close: []
  imported: [result: ImportResult]
}>()

const rawJson = ref('')
const preview = ref<ImportPreview | null>(null)
const strategy = ref<ImportConflictStrategy>('clone')
const busy = ref(false)
const error = ref<string | null>(null)

const strategyOptions = computed(() => [
  { value: 'clone' as const, label: 'Criar cópia', hint: 'Se já existir, cria com sufixo (-2).' },
  { value: 'reuse' as const, label: 'Reusar existente', hint: 'Mantém o que já existe neste projeto.' },
  { value: 'overwrite' as const, label: 'Sobrescrever', hint: 'Substitui os itens com mesmo ID.' },
])

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      rawJson.value = ''
      preview.value = null
      error.value = null
      strategy.value = 'clone'
    }
  },
)

async function runPreview(): Promise<void> {
  if (!rawJson.value.trim()) {
    preview.value = null
    error.value = null
    return
  }
  busy.value = true
  error.value = null
  try {
    preview.value = await previewImportBundle(props.projectId, rawJson.value)
  } catch (e) {
    preview.value = null
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

function onFileChange(event: Event): void {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  const reader = new FileReader()
  reader.onload = () => {
    rawJson.value = typeof reader.result === 'string' ? reader.result : ''
    void runPreview()
  }
  reader.readAsText(file)
  input.value = ''
}

async function confirmImport(): Promise<void> {
  if (!preview.value || busy.value) return
  busy.value = true
  error.value = null
  try {
    const result = await applyImportBundle(props.projectId, rawJson.value, strategy.value)
    emit('imported', result)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <UiModal :open="open" :title="title ?? 'Importar bundle JSON'" @close="emit('close')">
    <div class="flex flex-col gap-4">
      <div class="flex items-center justify-between gap-2">
        <span class="text-caption text-muted">
          Aceita bundles <code class="font-mono text-ink">vokia/role@1</code>,
          <code class="font-mono text-ink">vokia/agent@1</code>,
          <code class="font-mono text-ink">vokia/flow@1</code> ou JSON legado de agente.
        </span>
        <label class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-line bg-surface-2 px-2.5 py-1.5 text-caption font-medium text-ink hover:bg-hover">
          <Upload class="size-3.5" />
          <span>Arquivo .json</span>
          <input type="file" accept=".json,application/json" class="sr-only" @change="onFileChange" />
        </label>
      </div>

      <textarea
        v-model="rawJson"
        rows="7"
        placeholder='Cole o JSON exportado aqui...'
        class="w-full rounded-md border border-line bg-surface-2 p-2.5 font-mono text-caption text-ink outline-none focus:border-accent"
        @blur="runPreview"
      />

      <div class="flex items-center gap-2">
        <UiButton variant="quiet" size="sm" :disabled="!rawJson.trim() || busy" @press="runPreview">
          <FileJson class="size-3.5" />
          <span>Validar & pré-visualizar</span>
        </UiButton>
      </div>

      <p v-if="error" class="rounded-md border border-err/40 bg-err-soft px-3 py-2 text-caption text-err">
        {{ error }}
      </p>

      <div v-if="preview" class="flex flex-col gap-3 rounded-md border border-line bg-surface-2/60 p-3">
        <div class="flex items-center gap-2 text-caption font-medium text-ink">
          <CheckCircle2 class="size-4 text-ok" />
          <span>Detectado: <span class="font-mono">{{ preview.schema }}</span></span>
        </div>

        <div class="flex flex-wrap gap-2 text-tiny">
          <span v-if="preview.flows.length" class="rounded-full bg-surface px-2 py-0.5 text-ink">
            {{ preview.flows.length }} flow(s): {{ preview.flows.join(', ') }}
          </span>
          <span v-if="preview.agents.length" class="rounded-full bg-surface px-2 py-0.5 text-ink">
            {{ preview.agents.length }} agente(s): {{ preview.agents.join(', ') }}
          </span>
          <span v-if="preview.roles.length" class="rounded-full bg-surface px-2 py-0.5 text-ink">
            {{ preview.roles.length }} role(s): {{ preview.roles.join(', ') }}
          </span>
        </div>

        <div v-if="preview.conflicts.length" class="flex flex-col gap-2 rounded-md border border-warn/40 bg-warn-soft/50 p-2.5">
          <div class="flex items-center gap-1.5 text-caption font-medium text-ink">
            <AlertTriangle class="size-3.5 text-warn" />
            <span>{{ preview.conflicts.length }} conflito(s) detectado(s)</span>
          </div>
          <p class="text-tiny text-muted">{{ preview.conflicts.join(' · ') }}</p>
          <div class="grid grid-cols-1 gap-1.5 sm:grid-cols-3">
            <button
              v-for="opt in strategyOptions"
              :key="opt.value"
              type="button"
              :class="[
                'cursor-pointer rounded-md border px-2.5 py-1.5 text-left transition-colors',
                strategy === opt.value
                  ? 'border-accent bg-accent-soft/70 text-ink'
                  : 'border-line bg-surface text-muted hover:bg-hover',
              ]"
              @click="strategy = opt.value"
            >
              <div class="text-tiny font-semibold text-ink">{{ opt.label }}</div>
              <div class="text-tiny text-muted">{{ opt.hint }}</div>
            </button>
          </div>
        </div>
      </div>

      <div class="flex items-center justify-end gap-2 pt-1">
        <UiButton variant="quiet" size="sm" @press="emit('close')">Cancelar</UiButton>
        <UiButton variant="primary" size="sm" :disabled="!preview || busy" @press="confirmImport">
          {{ busy ? 'Importando...' : 'Importar' }}
        </UiButton>
      </div>
    </div>
  </UiModal>
</template>
