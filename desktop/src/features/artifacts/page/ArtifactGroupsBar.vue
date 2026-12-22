<script setup lang="ts">
import { FolderPlus, Pencil, Trash2 } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { useProjects } from '../../projects/useProjects'
import type { ArtifactSummary } from '../artifactApi'
import { useArtifacts } from '../useArtifacts'
import { ALL_GROUPS_FILTER, isCustomGroupFilter, UNGROUPED_FILTER } from './artifactGroupFilter'

const CHIP_CLASSES = 'inline-flex cursor-pointer items-center gap-1 rounded-full border px-2.5 py-0.5 text-tiny font-medium transition-colors'
const CHIP_ACTIVE_CLASSES = 'border-ink bg-ink text-paper'
const CHIP_IDLE_CLASSES = 'border-line bg-surface text-muted hover:bg-surface-2 hover:text-ink'
const NAME_INPUT_CLASSES = 'h-7 rounded-md border border-line bg-surface px-2 text-small text-ink'

const props = defineProps<{ documents: readonly ArtifactSummary[] }>()
const groupFilter = defineModel<string>({ required: true })
const creating = defineModel<boolean>('creating', { default: false })

const { t } = useI18n()
const artifacts = useArtifacts()
const projects = useProjects()
const newName = ref('')
const renamingId = ref<string | null>(null)
const renameName = ref('')

const activeGroup = computed(() => artifacts.groups.find((group) => group.id === groupFilter.value) ?? null)
const ungroupedCount = computed(() => props.documents.filter((doc) => !doc.groupId).length)
const countIn = (groupId: string) => props.documents.filter((doc) => doc.groupId === groupId).length
const chipClass = (value: string) => [CHIP_CLASSES, groupFilter.value === value ? CHIP_ACTIVE_CLASSES : CHIP_IDLE_CLASSES]

// O grupo escolhido foi apagado (aqui ou por um agente): volta para "Todos".
watch(
  () => artifacts.groups,
  (list) => {
    if (isCustomGroupFilter(groupFilter.value) && !list.some((group) => group.id === groupFilter.value)) groupFilter.value = ALL_GROUPS_FILTER
  },
)

function cancelCreate(): void {
  creating.value = false
  newName.value = ''
}

async function submitCreate(): Promise<void> {
  const name = newName.value.trim()
  if (!name) return
  const created = await artifacts.createGroup({ name })
  if (!created) return
  cancelCreate()
  groupFilter.value = created.id
}

function startRename(): void {
  if (!activeGroup.value) return
  renamingId.value = activeGroup.value.id
  renameName.value = activeGroup.value.name
}

async function submitRename(): Promise<void> {
  const id = renamingId.value
  const name = renameName.value.trim()
  if (!id || !name || !(await artifacts.updateGroup(id, { name }))) return
  renamingId.value = null
  renameName.value = ''
}

async function removeActive(): Promise<void> {
  if (activeGroup.value && (await artifacts.deleteGroup(activeGroup.value.id))) groupFilter.value = ALL_GROUPS_FILTER
}
</script>

<template>
  <div class="flex flex-wrap items-center gap-2" data-testid="artifact-groups-bar">
    <span class="text-caption font-medium text-muted">{{ t('artifacts.groups.label') }}</span>
    <button type="button" :class="chipClass(ALL_GROUPS_FILTER)" data-testid="artifact-group-chip-all" @click="groupFilter = ALL_GROUPS_FILTER">{{ t('artifacts.groups.all') }}</button>
    <button
      v-for="group in artifacts.groups"
      :key="group.id"
      type="button"
      :class="chipClass(group.id)"
      :title="group.description || group.id"
      :data-testid="`artifact-group-chip-${group.id}`"
      @click="groupFilter = group.id"
    >
      {{ group.name }}
      <span class="ml-1 text-tiny opacity-75">{{ countIn(group.id) }}</span>
    </button>
    <button v-if="artifacts.groups.length > 0" type="button" :class="chipClass(UNGROUPED_FILTER)" data-testid="artifact-group-chip-ungrouped" @click="groupFilter = UNGROUPED_FILTER">
      {{ t('artifacts.groups.ungrouped') }}
      <span class="ml-1 text-tiny opacity-75">{{ ungroupedCount }}</span>
    </button>

    <template v-if="activeGroup">
      <form v-if="renamingId === activeGroup.id" class="flex items-center gap-1.5" @submit.prevent="submitRename">
        <input
          v-model="renameName"
          type="text"
          :class="[NAME_INPUT_CLASSES, 'w-40']"
          :placeholder="t('artifacts.groups.namePlaceholder')"
          data-testid="artifact-group-rename-input"
          @keydown.esc.stop="renamingId = null"
        />
        <UiButton variant="quiet" size="sm" type="submit" :disabled="!renameName.trim() || artifacts.saving">{{ t('common.save') }}</UiButton>
        <UiButton variant="quiet" size="sm" @press="renamingId = null">{{ t('common.cancel') }}</UiButton>
      </form>
      <div v-else class="flex items-center gap-0.5">
        <UiTooltip :text="t('artifacts.groups.rename')">
          <UiButton variant="quiet" size="sm" class="px-1.5" :aria-label="t('artifacts.groups.rename')" data-testid="artifact-group-rename" @press="startRename">
            <UiIcon :icon="Pencil" :size="12" />
          </UiButton>
        </UiTooltip>
        <UiTooltip :text="t('artifacts.groups.delete')">
          <UiButton variant="quiet" size="sm" class="px-1.5 text-danger" :aria-label="t('artifacts.groups.delete')" :disabled="artifacts.saving" data-testid="artifact-group-delete" @press="removeActive">
            <UiIcon :icon="Trash2" :size="12" />
          </UiButton>
        </UiTooltip>
      </div>
    </template>

    <form v-if="creating" class="flex items-center gap-1.5" @submit.prevent="submitCreate">
      <input
        v-model="newName"
        type="text"
        :class="[NAME_INPUT_CLASSES, 'w-44']"
        :placeholder="t('artifacts.groups.namePlaceholder')"
        data-testid="artifact-group-new-input"
        @keydown.esc.stop="cancelCreate"
      />
      <UiButton variant="primary" size="sm" type="submit" :disabled="!newName.trim() || artifacts.saving">{{ t('common.create') }}</UiButton>
      <UiButton variant="quiet" size="sm" @press="cancelCreate">{{ t('common.cancel') }}</UiButton>
    </form>
    <UiTooltip v-else :text="t('artifacts.groups.new')">
      <UiButton variant="quiet" size="sm" class="px-1.5" :aria-label="t('artifacts.groups.new')" :disabled="!projects.selected || artifacts.saving" data-testid="artifact-group-new" @press="creating = true">
        <UiIcon :icon="FolderPlus" :size="13" />
      </UiButton>
    </UiTooltip>
  </div>
</template>
