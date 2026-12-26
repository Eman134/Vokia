<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiEmpty from '../../../ui/UiEmpty.vue'
import UiModal from '../../../ui/UiModal.vue'
import UiSegmented from '../../../ui/UiSegmented.vue'
import type { Sprint, SprintStatus } from '../backlogTypes'
import { useBacklog } from '../useBacklog'
import MilestoneForm, { type MilestoneFormPayload } from './MilestoneForm.vue'
import MilestoneRowCard from './MilestoneRowCard.vue'

type StatusTab = 'all' | SprintStatus

defineProps<{
  open: boolean
}>()

const emit = defineEmits<{
  close: []
  filterMilestone: [milestoneId: string]
}>()

const STATUS_GROUP_ORDER: readonly SprintStatus[] = ['ativa', 'planejada', 'encerrada']

const { t } = useI18n()
const backlog = useBacklog()

const activeTab = ref<StatusTab>('all')
const formOpen = ref(false)
const editingMilestone = ref<Sprint | null>(null)
const expandedCardsId = ref<string | null>(null)
const closingId = ref<string | null>(null)
const moveTargetId = ref('')
const deletingId = ref<string | null>(null)
const busy = ref(false)

const countByStatus = computed(() => {
  const counts: Record<SprintStatus, number> = { ativa: 0, planejada: 0, encerrada: 0 }
  for (const milestone of backlog.sprints) counts[milestone.status] += 1
  return counts
})

const tabOptions = computed(() => [
  { value: 'all' as const, label: t('backlog.sprints.tabAll', { count: backlog.sprints.length }) },
  { value: 'ativa' as const, label: t('backlog.sprints.tabActive', { count: countByStatus.value.ativa }) },
  { value: 'planejada' as const, label: t('backlog.sprints.tabPlanned', { count: countByStatus.value.planejada }) },
  { value: 'encerrada' as const, label: t('backlog.sprints.tabClosed', { count: countByStatus.value.encerrada }) },
])

const groupLabel = computed<Record<SprintStatus, string>>(() => ({
  ativa: t('backlog.sprints.groupActive'),
  planejada: t('backlog.sprints.groupPlanned'),
  encerrada: t('backlog.sprints.groupClosed'),
}))

const visibleGroups = computed(() => {
  const statuses = activeTab.value === 'all' ? STATUS_GROUP_ORDER : [activeTab.value]
  return statuses
    .map((status) => ({
      status,
      label: groupLabel.value[status],
      milestones: backlog.sprints.filter((milestone) => milestone.status === status),
    }))
    .filter((group) => group.milestones.length > 0)
})

const moveTargetOptions = computed(() =>
  backlog.sprints.filter((milestone) => milestone.id !== closingId.value && milestone.status !== 'encerrada'),
)

function openCreateForm(): void {
  editingMilestone.value = null
  closingId.value = null
  deletingId.value = null
  formOpen.value = true
}

function openEditForm(milestone: Sprint): void {
  editingMilestone.value = milestone
  closingId.value = null
  deletingId.value = null
  formOpen.value = true
}

function closeForm(): void {
  formOpen.value = false
  editingMilestone.value = null
}

async function handleFormSubmit(payload: MilestoneFormPayload): Promise<void> {
  busy.value = true
  try {
    if (editingMilestone.value) {
      const updated = await backlog.updateSprint(editingMilestone.value.id, {
        name: payload.name,
        goal: payload.goal,
        startsAt: payload.startsAt,
        endsAt: payload.endsAt,
      })
      if (updated) closeForm()
    } else {
      const created = await backlog.createSprint({
        name: payload.name,
        goal: payload.goal || undefined,
        startsAt: payload.startsAt,
        endsAt: payload.endsAt,
        status: payload.activateOnCreate ? 'ativa' : 'planejada',
      })
      if (created) closeForm()
    }
  } finally {
    busy.value = false
  }
}

async function activateMilestone(milestone: Sprint): Promise<void> {
  busy.value = true
  try {
    await backlog.activateSprint(milestone.id)
  } finally {
    busy.value = false
  }
}

async function setMilestoneStatus(milestone: Sprint, status: SprintStatus): Promise<void> {
  busy.value = true
  try {
    await backlog.updateSprint(milestone.id, { status })
  } finally {
    busy.value = false
  }
}

function startClose(milestone: Sprint): void {
  closingId.value = milestone.id
  deletingId.value = null
  moveTargetId.value = ''
}

async function confirmClose(milestoneId: string): Promise<void> {
  busy.value = true
  try {
    const closed = await backlog.closeSprint(milestoneId, moveTargetId.value || null)
    if (closed) {
      closingId.value = null
      moveTargetId.value = ''
    }
  } finally {
    busy.value = false
  }
}

async function confirmDelete(milestoneId: string): Promise<void> {
  busy.value = true
  try {
    const deleted = await backlog.deleteSprint(milestoneId)
    if (deleted) {
      deletingId.value = null
      if (expandedCardsId.value === milestoneId) expandedCardsId.value = null
    }
  } finally {
    busy.value = false
  }
}

function viewOnBoard(milestoneId: string): void {
  emit('filterMilestone', milestoneId)
  closeModal()
}

function closeModal(): void {
  closeForm()
  closingId.value = null
  deletingId.value = null
  expandedCardsId.value = null
  emit('close')
}
</script>

<template>
  <UiModal
    :open="open"
    :title="t('backlog.sprints.modalTitle')"
    :subtitle="t('backlog.sprints.modalSubtitle')"
    size="lg"
    :busy="busy"
    test-id="sprint-manager-modal"
    body-class="flex flex-col gap-4"
    @close="closeModal()"
  >
    <template #header-actions>
      <UiButton v-if="!formOpen" variant="primary" size="sm" data-testid="sprint-new-btn" @press="openCreateForm()">
        {{ t('backlog.sprints.newSprint') }}
      </UiButton>
    </template>

    <MilestoneForm
      v-if="formOpen"
      :editing="editingMilestone"
      :has-active-milestone="backlog.activeSprint !== null"
      :busy="busy"
      @submit="handleFormSubmit"
      @cancel="closeForm()"
    />

    <div v-if="backlog.sprints.length > 0" class="flex flex-wrap items-center justify-between gap-2">
      <UiSegmented
        v-model="activeTab"
        :options="tabOptions"
        :label="t('backlog.sprints.tabsAria')"
        wrap
      />
    </div>

    <div v-if="backlog.sprints.length === 0 && !formOpen" class="py-8">
      <UiEmpty
        :title="t('backlog.sprints.empty')"
        :text="t('backlog.sprints.emptyDescription')"
      >
        <template #action>
          <UiButton variant="primary" size="sm" data-testid="milestone-empty-create-btn" @press="openCreateForm()">
            {{ t('backlog.sprints.createFirst') }}
          </UiButton>
        </template>
      </UiEmpty>
    </div>

    <p v-else-if="visibleGroups.length === 0 && !formOpen" class="py-6 text-center text-caption text-muted">
      {{ t('backlog.sprints.emptyFiltered') }}
    </p>

    <section v-for="group in visibleGroups" :key="group.status" class="flex flex-col gap-2.5">
      <h4 v-if="activeTab === 'all'" class="text-label font-semibold text-muted">{{ group.label }}</h4>
      <MilestoneRowCard
        v-for="milestone in group.milestones"
        :key="milestone.id"
        :milestone="milestone"
        :has-other-active="backlog.activeSprint !== null && backlog.activeSprint.id !== milestone.id"
        :busy="busy"
        :expanded-cards="expandedCardsId === milestone.id"
        :closing="closingId === milestone.id"
        :deleting="deletingId === milestone.id"
        :move-target-id="moveTargetId"
        :move-target-options="moveTargetOptions"
        @toggle-cards="expandedCardsId = expandedCardsId === milestone.id ? null : milestone.id"
        @view-on-board="viewOnBoard(milestone.id)"
        @activate="activateMilestone(milestone)"
        @pause="setMilestoneStatus(milestone, 'planejada')"
        @reopen="setMilestoneStatus(milestone, 'planejada')"
        @edit="openEditForm(milestone)"
        @start-close="startClose(milestone)"
        @cancel-close="closingId = null"
        @confirm-close="confirmClose(milestone.id)"
        @update:move-target-id="moveTargetId = $event"
        @start-delete="deletingId = milestone.id; closingId = null"
        @cancel-delete="deletingId = null"
        @confirm-delete="confirmDelete(milestone.id)"
      />
    </section>
  </UiModal>
</template>
