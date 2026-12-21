<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import UiButton from '../../../ui/UiButton.vue'
import UiModal from '../../../ui/UiModal.vue'
import { listProjectsCatalogSummary, type ProjectCatalogSummary } from '../../portability/portabilityApi'
import { useProjects } from '../../projects/useProjects'
import type { EphemeralMember, EphemeralRoom } from './ephemeralApi'
import { useEphemeral } from './useEphemeral'

export type EphemeralCreateMode = 'chat' | 'channel' | 'thread'

const props = defineProps<{
  open: boolean
  mode: EphemeralCreateMode
}>()

const emit = defineEmits<{
  close: []
  created: [room: EphemeralRoom]
}>()

const PROVIDER_OPTIONS = [
  { id: 'claude', label: 'Claude Code', models: ['sonnet', 'opus', 'haiku'] },
  { id: 'codex', label: 'Codex CLI', models: ['gpt-5', 'gpt-5-codex', 'o3'] },
  { id: 'gemini', label: 'Gemini CLI', models: ['gemini-2.5-pro', 'gemini-2.5-flash'] },
  { id: 'opencode', label: 'OpenCode', models: [] },
] as const

const projects = useProjects()
const ephemeral = useEphemeral()

const title = ref('')
const projectId = ref<number | null>(null)
const providerId = ref<string>('claude')
const model = ref<string>('')
const instructions = ref('')
const autoCleanupHours = ref<number | null>(24)
const catalogs = ref<ProjectCatalogSummary[]>([])
const selectedMembers = ref<EphemeralMember[]>([])
const busy = ref(false)
const error = ref<string | null>(null)

const isTemporary = computed(() => props.mode !== 'thread')
const roomKind = computed<'chat' | 'channel'>(() =>
  props.mode === 'channel' ? 'channel' : 'chat',
)

const modalTitle = computed(() => {
  if (props.mode === 'thread') return 'Nova thread livre (sem card)'
  if (props.mode === 'channel') return 'Novo canal temporário'
  return 'Novo chat rápido temporário'
})

const activeProvider = computed(
  () => PROVIDER_OPTIONS.find((p) => p.id === providerId.value) ?? PROVIDER_OPTIONS[0],
)

watch(
  () => props.open,
  async (isOpen) => {
    if (!isOpen) return
    title.value = ''
    projectId.value = props.mode === 'thread' ? (projects.selected?.id ?? null) : null
    providerId.value = 'claude'
    model.value = ''
    instructions.value = ''
    autoCleanupHours.value = props.mode === 'thread' ? null : 24
    selectedMembers.value = []
    error.value = null
    try {
      catalogs.value = await listProjectsCatalogSummary()
    } catch {
      catalogs.value = []
    }
  },
)

function isSelected(pId: number, agentId: string): boolean {
  return selectedMembers.value.some((m) => m.projectId === pId && m.agentId === agentId)
}

function toggleMember(pId: number, agentId: string, agentName: string, avatar: string): void {
  if (roomKind.value === 'chat') {
    selectedMembers.value = isSelected(pId, agentId)
      ? []
      : [{ projectId: pId, agentId, agentName, avatar }]
    return
  }
  if (isSelected(pId, agentId)) {
    selectedMembers.value = selectedMembers.value.filter(
      (m) => !(m.projectId === pId && m.agentId === agentId),
    )
  } else {
    selectedMembers.value = [
      ...selectedMembers.value,
      { projectId: pId, agentId, agentName, avatar },
    ]
  }
}

async function submit(): Promise<void> {
  if (busy.value) return
  busy.value = true
  error.value = null
  try {
    const defaultTitle =
      selectedMembers.value.length === 1
        ? `${props.mode === 'thread' ? 'Thread' : 'Chat'} · ${selectedMembers.value[0].agentName ?? selectedMembers.value[0].agentId}`
        : props.mode === 'thread'
          ? 'Nova thread'
          : props.mode === 'channel'
            ? 'Canal temporário'
            : 'Chat rápido'
    const room = await ephemeral.create({
      kind: roomKind.value,
      title: title.value.trim() || defaultTitle,
      projectId: projectId.value,
      members: selectedMembers.value,
      instructions: instructions.value.trim(),
      autoCleanupHours: isTemporary.value ? autoCleanupHours.value : null,
      isTemporary: isTemporary.value,
      providerId: providerId.value || null,
      model: model.value.trim() || null,
    })
    emit('created', room)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <UiModal :open="open" :title="modalTitle" @close="emit('close')">
    <div class="flex flex-col gap-4">
      <div class="flex flex-col gap-1.5">
        <label class="text-caption font-medium text-ink">Título</label>
        <input
          v-model="title"
          type="text"
          :placeholder="mode === 'thread' ? 'Ex: Investigar performance da busca' : 'Ex: Debug rápido / brainstorm'"
          class="w-full rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
        />
      </div>

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div class="flex flex-col gap-1.5">
          <label class="text-caption font-medium text-ink">Provider / CLI</label>
          <select
            v-model="providerId"
            class="w-full rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
          >
            <option v-for="p in PROVIDER_OPTIONS" :key="p.id" :value="p.id">
              {{ p.label }}
            </option>
          </select>
        </div>

        <div class="flex flex-col gap-1.5">
          <label class="text-caption font-medium text-ink">Modelo (opcional)</label>
          <input
            v-model="model"
            type="text"
            list="ephemeral-model-presets"
            placeholder="Padrão do CLI"
            class="w-full rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
          />
          <datalist id="ephemeral-model-presets">
            <option v-for="m in activeProvider.models" :key="m" :value="m" />
          </datalist>
        </div>
      </div>

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div class="flex flex-col gap-1.5">
          <label class="text-caption font-medium text-ink">Contexto de projeto (opcional)</label>
          <select
            v-model="projectId"
            class="w-full rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
          >
            <option :value="null">Nenhum (diretório isolado)</option>
            <option v-for="proj in projects.projects" :key="proj.id" :value="proj.id">
              {{ proj.name }}
            </option>
          </select>
        </div>

        <div v-if="isTemporary" class="flex flex-col gap-1.5">
          <label class="text-caption font-medium text-ink">Auto-limpeza</label>
          <select
            v-model="autoCleanupHours"
            class="w-full rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
          >
            <option :value="24">Após 24h inativo</option>
            <option :value="72">Após 3 dias inativo</option>
            <option :value="168">Após 7 dias inativo</option>
            <option :value="null">Apenas manual</option>
          </select>
        </div>
      </div>

      <div class="flex flex-col gap-2">
        <label class="text-caption font-medium text-ink">
          {{ mode === 'channel' ? 'Agentes participantes (opcional)' : 'Agente (opcional — ou use direto o modelo acima)' }}
        </label>
        <div class="flex max-h-40 flex-col gap-2 overflow-y-auto rounded-md border border-line bg-surface-2/40 p-2">
          <div v-for="catalog in catalogs" :key="catalog.projectId" class="flex flex-col gap-1">
            <span class="px-1 text-tiny font-semibold uppercase tracking-wide text-muted">
              {{ catalog.projectName }}
            </span>
            <div class="flex flex-wrap gap-1.5">
              <button
                v-for="agent in catalog.agents"
                :key="`${catalog.projectId}-${agent.id}`"
                type="button"
                :class="[
                  'cursor-pointer rounded-full border px-2.5 py-1 text-tiny transition-colors',
                  isSelected(catalog.projectId, agent.id)
                    ? 'border-accent bg-accent-soft text-ink font-medium'
                    : 'border-line bg-surface text-muted hover:bg-hover hover:text-ink',
                ]"
                @click="toggleMember(catalog.projectId, agent.id, agent.name, agent.avatar)"
              >
                {{ agent.name }}
              </button>
            </div>
          </div>
          <p v-if="catalogs.length === 0" class="py-2 text-center text-tiny text-muted">
            Sem agentes — usará diretamente {{ activeProvider.label }}.
          </p>
        </div>
      </div>

      <div class="flex flex-col gap-1.5">
        <label class="text-caption font-medium text-ink">Instruções extras (opcional)</label>
        <textarea
          v-model="instructions"
          rows="2"
          placeholder="Contexto ou restrições livres..."
          class="w-full rounded-md border border-line bg-surface-2 p-2.5 text-caption text-ink outline-none focus:border-accent"
        />
      </div>

      <p v-if="error" class="rounded-md border border-err/40 bg-err-soft px-3 py-2 text-caption text-err">
        {{ error }}
      </p>

      <div class="flex items-center justify-end gap-2 pt-1">
        <UiButton variant="quiet" size="sm" @press="emit('close')">Cancelar</UiButton>
        <UiButton variant="primary" size="sm" :disabled="busy" @press="submit">
          {{ busy ? 'Criando...' : mode === 'thread' ? 'Criar thread' : mode === 'channel' ? 'Criar canal' : 'Iniciar chat' }}
        </UiButton>
      </div>
    </div>
  </UiModal>
</template>
