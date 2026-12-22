<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import { useErrorBalloon } from '../balloon/useErrorBalloon'
import { HAND_SELECTED_CLASSES } from '../../ui/handDrawn'
import {
  DELETE_CONFIRM_LABEL,
  DELETE_LABEL,
  EDIT_LABEL,
  NEW_ROLE_LABEL,
  NO_ROLES_TEXT,
  ROLE_DELETE_MESSAGE,
  ROLE_EMPTY_DESCRIPTION,
  ROLE_EMPTY_INSTRUCTIONS,
} from './agentesCopy'
import RoleDialog from './RoleDialog.vue'
import type { Role } from './rolesApi'
import { useRoles } from './useRoles'

const LIST_CLASSES = 'flex w-full min-w-0 flex-col gap-2 rounded-md border border-line bg-surface p-3'
const FICHA_CLASSES =
  'flex w-full min-w-0 flex-col gap-3 rounded-md border border-line bg-surface p-3.5 @3xl/page:sticky @3xl/page:top-0'
const ROW_BASE_CLASSES = 'flex cursor-pointer flex-col gap-0.5 rounded-md border-[1.5px] px-2.5 py-1.5 text-left transition-colors'
const ROW_ACTIVE_CLASSES = HAND_SELECTED_CLASSES
const ROW_INACTIVE_CLASSES = 'border-transparent hover:border-line/70 hover:bg-surface-2/70'
const NAME_CLASSES = 'truncate text-control font-semibold text-ink'
const COLUMNS_CLASSES =
  'grid min-h-0 min-w-0 flex-1 grid-cols-1 items-start gap-4 overflow-y-auto pb-16 @3xl/page:grid-cols-[minmax(0,1fr)_minmax(0,360px)] @5xl/page:grid-cols-[minmax(0,1fr)_minmax(0,440px)]'
const BODY_CLASSES = 'whitespace-pre-wrap text-body leading-relaxed text-ink'

const { t } = useI18n()
const roles = useRoles()
const selectedId = ref<string | null>(null)
const dialog = ref<{ role?: Role } | null>(null)
const { reportError } = useErrorBalloon()
const removing = ref(false)
const instructionsExpanded = ref(false)

const selected = computed(
  () => roles.roles.find((role) => role.id === selectedId.value) ?? roles.roles[0] ?? null,
)
const instructionsText = computed(() => selected.value?.instructions || ROLE_EMPTY_INSTRUCTIONS)
const isLongInstructions = computed(
  () => instructionsText.value.length > 320 || instructionsText.value.split('\n').length > 7,
)

watch(
  () => selected.value?.id,
  () => {
    instructionsExpanded.value = false
  },
)

function onSaved(role: Role): void {
  selectedId.value = role.id
}

async function removeSelected(): Promise<void> {
  const role = selected.value
  if (!role || removing.value) return
  removing.value = true
  try {
    await roles.remove(role.id)
    selectedId.value = null
  } catch (error) {
    reportError(error)
  } finally {
    removing.value = false
  }
}
</script>

<template>
  <div :class="COLUMNS_CLASSES">
    <div :class="LIST_CLASSES">
      <div class="flex items-center justify-between gap-2 border-b border-line/70 pb-2">
        <span class="px-1 text-tiny font-semibold uppercase tracking-wider text-muted">{{ roles.roles.length }}</span>
        <UiCreateButton @press="dialog = {}">{{ NEW_ROLE_LABEL }}</UiCreateButton>
      </div>
      <p v-if="roles.roles.length === 0" class="py-4 text-center text-caption text-muted">{{ NO_ROLES_TEXT }}</p>
      <div v-else class="grid grid-cols-1 gap-1.5 @lg/page:grid-cols-2">
        <button
          v-for="role in roles.roles"
          :key="role.id"
          type="button"
          :class="[ROW_BASE_CLASSES, selected?.id === role.id ? ROW_ACTIVE_CLASSES : ROW_INACTIVE_CLASSES]"
          :aria-pressed="selected?.id === role.id"
          @click="selectedId = role.id"
        >
          <b :class="NAME_CLASSES">{{ role.name }}</b>
          <span class="truncate text-caption text-muted">{{ role.description || ROLE_EMPTY_DESCRIPTION }}</span>
        </button>
      </div>
    </div>

    <aside v-if="selected" :class="FICHA_CLASSES">
      <div class="flex flex-wrap items-start justify-between gap-2 border-b border-line pb-3">
        <div class="flex min-w-0 flex-1 flex-col gap-0.5">
          <b :class="NAME_CLASSES">{{ selected.name }}</b>
          <span class="text-caption text-muted">{{ selected.description || ROLE_EMPTY_DESCRIPTION }}</span>
        </div>
        <div class="flex shrink-0 items-center gap-1.5">
          <UiButton variant="primary" size="sm" @press="dialog = { role: selected }">{{ EDIT_LABEL }}</UiButton>
          <UiConfirm
            :label="DELETE_LABEL"
            :message="ROLE_DELETE_MESSAGE"
            :confirm-label="DELETE_CONFIRM_LABEL"
            :busy="removing"
            @confirm="removeSelected()"
          />
        </div>
      </div>

      <div class="relative">
        <p
          :class="[
            BODY_CLASSES,
            !instructionsExpanded && isLongInstructions ? 'max-h-52 overflow-hidden' : 'max-h-[55vh] overflow-y-auto pr-1',
          ]"
        >
          {{ instructionsText }}
        </p>
        <div
          v-if="!instructionsExpanded && isLongInstructions"
          aria-hidden="true"
          class="pointer-events-none absolute inset-x-0 bottom-0 h-12 bg-gradient-to-t from-surface to-transparent"
        />
      </div>

      <button
        v-if="isLongInstructions"
        type="button"
        class="self-start cursor-pointer text-caption font-medium text-accent hover:underline"
        @click="instructionsExpanded = !instructionsExpanded"
      >
        {{ t(instructionsExpanded ? 'team.message.collapse' : 'team.message.expand') }}
      </button>

    </aside>

    <RoleDialog v-if="dialog" :role="dialog.role" @saved="onSaved" @close="dialog = null" />
  </div>
</template>
