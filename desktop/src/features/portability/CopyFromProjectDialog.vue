<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Copy } from 'lucide-vue-next'
import UiButton from '../../ui/UiButton.vue'
import UiModal from '../../ui/UiModal.vue'
import {
  cloneFromProject,
  listProjectsCatalogSummary,
  type ImportResult,
  type PortabilityKind,
  type ProjectCatalogSummary,
} from './portabilityApi'

const props = defineProps<{
  open: boolean
  targetProjectId: number
  kind: PortabilityKind
  title?: string
}>()

const emit = defineEmits<{
  close: []
  copied: [result: ImportResult]
}>()

const catalogs = ref<ProjectCatalogSummary[]>([])
const sourceProjectId = ref<number | null>(null)
const selectedIds = ref<string[]>([])
const busy = ref(false)
const error = ref<string | null>(null)

const otherProjects = computed(() =>
  catalogs.value.filter((c) => c.projectId !== props.targetProjectId),
)

const activeSource = computed(
  () => otherProjects.value.find((c) => c.projectId === sourceProjectId.value) ?? null,
)

const items = computed(() => {
  const src = activeSource.value
  if (!src) return []
  if (props.kind === 'role') {
    return src.roles.map((r) => ({ id: r.id, label: r.name, hint: r.description || 'Role' }))
  }
  if (props.kind === 'agent') {
    return src.agents.map((a) => ({ id: a.id, label: a.name, hint: a.role }))
  }
  return src.flows.map((f) => ({
    id: f.id,
    label: f.name,
    hint: `${f.agentCount} agente(s)${f.leaderAgent ? ` · líder: ${f.leaderAgent}` : ''}`,
  }))
})

watch(
  () => props.open,
  async (isOpen) => {
    if (!isOpen) return
    error.value = null
    selectedIds.value = []
    busy.value = true
    try {
      catalogs.value = await listProjectsCatalogSummary()
      sourceProjectId.value = otherProjects.value[0]?.projectId ?? null
    } catch (e) {
      error.value = String(e)
    } finally {
      busy.value = false
    }
  },
)

watch(sourceProjectId, () => {
  selectedIds.value = []
})

function toggle(id: string): void {
  if (selectedIds.value.includes(id)) {
    selectedIds.value = selectedIds.value.filter((x) => x !== id)
  } else {
    selectedIds.value = [...selectedIds.value, id]
  }
}

async function confirmCopy(): Promise<void> {
  if (!sourceProjectId.value || selectedIds.value.length === 0 || busy.value) return
  busy.value = true
  error.value = null
  try {
    const result = await cloneFromProject(
      sourceProjectId.value,
      props.targetProjectId,
      props.kind,
      selectedIds.value,
    )
    emit('copied', result)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <UiModal :open="open" :title="title ?? 'Copiar de outro projeto'" @close="emit('close')">
    <div class="flex flex-col gap-4">
      <div v-if="otherProjects.length === 0" class="rounded-md border border-line bg-surface-2 px-3 py-4 text-center text-caption text-muted">
        Nenhum outro projeto disponível para copiar.
      </div>

      <template v-else>
        <div class="flex flex-col gap-1.5">
          <label class="text-caption font-medium text-ink">Projeto de origem</label>
          <select
            v-model="sourceProjectId"
            class="w-full rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
          >
            <option v-for="proj in otherProjects" :key="proj.projectId" :value="proj.projectId">
              {{ proj.projectName }}
            </option>
          </select>
        </div>

        <div class="flex max-h-60 flex-col gap-1.5 overflow-y-auto">
          <label
            v-for="item in items"
            :key="item.id"
            class="flex cursor-pointer items-center justify-between gap-2 rounded-md border border-line bg-surface-2/60 px-3 py-2 hover:bg-hover"
          >
            <div class="flex items-center gap-2.5">
              <input
                type="checkbox"
                class="size-4 cursor-pointer accent-accent"
                :checked="selectedIds.includes(item.id)"
                @change="toggle(item.id)"
              />
              <div class="flex flex-col">
                <span class="text-caption font-medium text-ink">{{ item.label }}</span>
                <span class="text-tiny text-muted">{{ item.hint }}</span>
              </div>
            </div>
          </label>
          <p v-if="items.length === 0" class="py-3 text-center text-caption text-muted">
            Este projeto ainda não possui itens deste tipo.
          </p>
        </div>

        <p v-if="kind === 'flow'" class="text-tiny text-muted">
          Copiar um flow também traz automaticamente as layers, agentes e roles referenciados por ele.
        </p>
      </template>

      <p v-if="error" class="rounded-md border border-err/40 bg-err-soft px-3 py-2 text-caption text-err">
        {{ error }}
      </p>

      <div class="flex items-center justify-end gap-2 pt-1">
        <UiButton variant="quiet" size="sm" @press="emit('close')">Cancelar</UiButton>
        <UiButton
          variant="primary"
          size="sm"
          :disabled="!sourceProjectId || selectedIds.length === 0 || busy"
          @press="confirmCopy"
        >
          <Copy class="size-3.5" />
          <span>{{ busy ? 'Copiando...' : `Copiar (${selectedIds.length})` }}</span>
        </UiButton>
      </div>
    </div>
  </UiModal>
</template>
