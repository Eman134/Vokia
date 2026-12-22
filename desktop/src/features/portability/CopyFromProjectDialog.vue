<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { Check, ChevronDown, Copy, Folder, Search } from 'lucide-vue-next'
import ProjectIcon from '../projects/ProjectIcon.vue'
import { projectColorOf } from '../projects/projectColors'
import { useProjects } from '../projects/useProjects'
import { INK_FOCUS_CLASSES, SELECTED_CHOICE_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import UiModal from '../../ui/UiModal.vue'
import UiNotice from '../../ui/UiNotice.vue'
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

const projectsStore = useProjects()
const catalogs = ref<ProjectCatalogSummary[]>([])
const sourceProjectId = ref<number | null>(null)
const selectedIds = ref<string[]>([])
const busy = ref(false)
const error = ref<string | null>(null)

const dropdownOpen = ref(false)
const dropdownQuery = ref('')
const triggerRef = ref<HTMLButtonElement | null>(null)
const menuRef = ref<HTMLElement | null>(null)
const menuStyle = ref<Record<string, string>>({})

const otherProjects = computed(() =>
  catalogs.value.filter((c) => c.projectId !== props.targetProjectId),
)

const filteredProjects = computed(() => {
  const q = dropdownQuery.value.trim().toLowerCase()
  if (!q) return otherProjects.value
  return otherProjects.value.filter((p) => p.projectName.toLowerCase().includes(q))
})

const activeSource = computed(
  () => otherProjects.value.find((c) => c.projectId === sourceProjectId.value) ?? null,
)

function projectMeta(projectId: number) {
  return projectsStore.projects.find((p) => p.id === projectId) ?? null
}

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
    dropdownOpen.value = false
    dropdownQuery.value = ''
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

function updateMenuPosition(): void {
  const rect = triggerRef.value?.getBoundingClientRect()
  if (!rect) return
  const width = Math.max(rect.width, 220)
  const left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8))
  const top = Math.min(rect.bottom + 6, window.innerHeight - 240)
  menuStyle.value = {
    left: `${left}px`,
    top: `${top}px`,
    width: `${width}px`,
  }
}

function toggleDropdown(): void {
  if (dropdownOpen.value) {
    dropdownOpen.value = false
    return
  }
  dropdownQuery.value = ''
  updateMenuPosition()
  dropdownOpen.value = true
}

function selectSourceProject(projectId: number): void {
  sourceProjectId.value = projectId
  dropdownOpen.value = false
  triggerRef.value?.focus()
}

function toggle(id: string): void {
  if (selectedIds.value.includes(id)) {
    selectedIds.value = selectedIds.value.filter((x) => x !== id)
  } else {
    selectedIds.value = [...selectedIds.value, id]
  }
}

function onPointerDown(event: PointerEvent): void {
  if (!dropdownOpen.value) return
  const target = event.target
  if (target instanceof Node) {
    if (menuRef.value?.contains(target) || triggerRef.value?.contains(target)) return
  }
  dropdownOpen.value = false
}

function onKeydown(event: KeyboardEvent): void {
  if (dropdownOpen.value && event.key === 'Escape') {
    event.stopPropagation()
    dropdownOpen.value = false
    triggerRef.value?.focus()
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', onPointerDown)
  window.addEventListener('keydown', onKeydown, true)
})

onUnmounted(() => {
  window.removeEventListener('pointerdown', onPointerDown)
  window.removeEventListener('keydown', onKeydown, true)
})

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
      <div
        v-if="otherProjects.length === 0"
        class="rounded-md border border-dashed border-line bg-surface-2/60 px-3 py-6 text-center text-caption text-muted"
      >
        Nenhum outro projeto disponível para copiar.
      </div>

      <template v-else>
        <div class="flex flex-col gap-1.5">
          <span class="text-caption font-medium text-ink">Projeto de origem</span>
          <button
            ref="triggerRef"
            type="button"
            aria-haspopup="listbox"
            :aria-expanded="dropdownOpen"
            :class="[
              'flex w-full cursor-pointer items-center gap-2 rounded-md border border-line bg-paper px-3 py-2 text-left text-caption text-ink transition-colors hover:border-ink/30',
              dropdownOpen && 'border-accent',
              INK_FOCUS_CLASSES,
            ]"
            @click="toggleDropdown"
          >
            <ProjectIcon
              v-if="activeSource && projectMeta(activeSource.projectId)"
              :icon="projectMeta(activeSource.projectId)!.symbol"
              :color="projectColorOf(projectMeta(activeSource.projectId)!)"
              class="size-4 shrink-0"
            />
            <Folder v-else class="size-4 shrink-0 text-muted" />
            <span class="min-w-0 flex-1 truncate font-medium">
              {{ activeSource?.projectName ?? 'Selecionar projeto' }}
            </span>
            <ChevronDown
              class="size-3.5 shrink-0 text-muted transition-transform duration-150"
              :class="dropdownOpen && 'rotate-180'"
            />
          </button>
        </div>

        <div class="flex max-h-60 flex-col gap-1.5 overflow-y-auto">
          <label
            v-for="item in items"
            :key="item.id"
            :class="[
              'flex cursor-pointer items-center gap-2.5 rounded-md border px-3 py-2.5 transition-colors',
              selectedIds.includes(item.id)
                ? SELECTED_CHOICE_CLASSES
                : 'border-line bg-surface-2/50 hover:border-ink/25 hover:bg-hover',
            ]"
          >
            <input
              type="checkbox"
              class="size-4 shrink-0 cursor-pointer accent-accent"
              :checked="selectedIds.includes(item.id)"
              @change="toggle(item.id)"
            />
            <div class="flex min-w-0 flex-col">
              <span class="truncate text-caption font-medium text-ink">{{ item.label }}</span>
              <span class="truncate text-tiny text-muted">{{ item.hint }}</span>
            </div>
          </label>
          <p v-if="items.length === 0" class="py-4 text-center text-caption text-muted">
            Este projeto ainda não possui itens deste tipo.
          </p>
        </div>

        <p v-if="kind === 'flow'" class="text-tiny text-muted">
          Copiar um flow também traz automaticamente as layers, agentes e roles referenciados por ele.
        </p>
      </template>

      <UiNotice v-if="error" :text="error" @close="error = null" />

      <div class="flex items-center justify-end gap-2 border-t border-line pt-3">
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

    <Teleport to="body">
      <div
        v-if="dropdownOpen"
        ref="menuRef"
        role="listbox"
        :style="menuStyle"
        class="fixed z-70 flex flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper"
      >
        <div
          v-if="otherProjects.length > 4"
          class="flex items-center gap-2 border-b border-line bg-paper/80 px-2.5 py-2"
        >
          <Search class="size-3.5 shrink-0 text-muted" />
          <input
            v-model="dropdownQuery"
            type="text"
            placeholder="Buscar projetos..."
            class="min-w-0 flex-1 border-0 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
          />
        </div>
        <div class="flex max-h-56 flex-col gap-0.5 overflow-y-auto p-1">
          <button
            v-for="proj in filteredProjects"
            :key="proj.projectId"
            type="button"
            role="option"
            :aria-selected="proj.projectId === sourceProjectId"
            :class="[
              'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-caption transition-colors',
              proj.projectId === sourceProjectId
                ? 'bg-surface-2 font-semibold text-ink'
                : 'text-ink hover:bg-hover/70',
              INK_FOCUS_CLASSES,
            ]"
            @click="selectSourceProject(proj.projectId)"
          >
            <ProjectIcon
              v-if="projectMeta(proj.projectId)"
              :icon="projectMeta(proj.projectId)!.symbol"
              :color="projectColorOf(projectMeta(proj.projectId)!)"
              class="size-4 shrink-0"
            />
            <Folder v-else class="size-4 shrink-0 text-muted" />
            <span class="min-w-0 flex-1 truncate">{{ proj.projectName }}</span>
            <Check
              v-if="proj.projectId === sourceProjectId"
              class="size-3.5 shrink-0 text-accent"
            />
          </button>
          <p v-if="filteredProjects.length === 0" class="px-2 py-3 text-center text-tiny text-faint">
            Nenhum projeto encontrado.
          </p>
        </div>
      </div>
    </Teleport>
  </UiModal>
</template>
