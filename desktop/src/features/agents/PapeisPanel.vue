<script setup lang="ts">
import { ArrowUpRight, Check, Copy, Files, Globe, Search, Users, X } from 'lucide-vue-next'
import { computed, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { HAND_SELECTED_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { useErrorBalloon } from '../balloon/useErrorBalloon'
import { useGlobalCatalog } from '../orchestration/useGlobalCatalog'
import { useProjects } from '../projects/useProjects'
import AgentPortrait from '../team/AgentPortrait.vue'
import type { AgentProfile } from '../team/teamApi'
import { normalizeName, useRoster } from '../team/useRoster'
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
import RoleDialog, { type RoleTemplate } from './RoleDialog.vue'
import type { Role } from './rolesApi'
import { useRoles } from './useRoles'

const LIST_CLASSES = 'flex w-full min-w-0 flex-col gap-2.5 rounded-md border border-line bg-surface p-3'
const FICHA_CLASSES =
  'flex w-full min-w-0 flex-col gap-3 rounded-md border border-line bg-surface p-3.5 @3xl/page:sticky @3xl/page:top-0 @3xl/page:max-h-[calc(100vh-10rem)] @3xl/page:overflow-y-auto'
const ROW_BASE_CLASSES = 'flex cursor-pointer flex-col gap-1 rounded-md border-[1.5px] px-2.5 py-2 text-left transition-colors'
const ROW_ACTIVE_CLASSES = HAND_SELECTED_CLASSES
const ROW_INACTIVE_CLASSES = 'border-transparent hover:border-line/70 hover:bg-surface-2/70'
const NAME_CLASSES = 'truncate text-control font-semibold text-ink'
const COLUMNS_CLASSES =
  'grid min-h-0 min-w-0 flex-1 grid-cols-1 items-start gap-4 overflow-y-auto pb-16 @3xl/page:grid-cols-[minmax(0,1fr)_minmax(0,360px)] @5xl/page:grid-cols-[minmax(0,1fr)_minmax(0,440px)]'
const BODY_CLASSES = 'whitespace-pre-wrap text-body leading-relaxed text-ink'
const SEARCH_CLASSES = `h-8 w-full min-w-0 rounded-md border border-line bg-surface pl-8 pr-7 text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const COPY_FEEDBACK_MS = 2000

const props = defineProps<{ focusRoleName?: string | null }>()
const emit = defineEmits<{ openAgent: [agentId: string] }>()

const { t } = useI18n()
const roles = useRoles()
const roster = useRoster()
const projects = useProjects()
const globalCatalog = useGlobalCatalog()
const selectedId = ref<string | null>(null)
const query = ref('')
const dialog = ref<{ role?: Role; template?: RoleTemplate } | null>(null)
const { reportError } = useErrorBalloon()
const removing = ref(false)
const instructionsExpanded = ref(false)
const copied = ref(false)
let copyTimer: ReturnType<typeof setTimeout> | null = null

const agentsByRole = computed(() => {
  const map = new Map<string, AgentProfile[]>()
  for (const agent of roster.agents) {
    const key = agent.role.toLowerCase()
    map.set(key, [...(map.get(key) ?? []), agent])
  }
  return map
})

function agentsOfRole(role: Role): AgentProfile[] {
  return agentsByRole.value.get(role.name.toLowerCase()) ?? []
}

function isGlobalRole(roleId: string): boolean {
  return globalCatalog.isGlobal('role', projects.selected?.id, roleId)
}

const visibleRoles = computed(() => {
  const key = normalizeName(query.value.trim())
  if (!key) return roles.roles
  return roles.roles.filter((role) =>
    [role.name, role.description].some((text) => normalizeName(text).includes(key)),
  )
})

const selected = computed(
  () => visibleRoles.value.find((role) => role.id === selectedId.value) ?? visibleRoles.value[0] ?? null,
)
const selectedAgents = computed(() => (selected.value ? agentsOfRole(selected.value) : []))
const instructionsText = computed(() => selected.value?.instructions || ROLE_EMPTY_INSTRUCTIONS)
const isLongInstructions = computed(
  () => instructionsText.value.length > 320 || instructionsText.value.split('\n').length > 7,
)

function focusByName(roleName: string | null | undefined): void {
  if (!roleName) return
  const match = roles.roles.find((role) => role.name.toLowerCase() === roleName.toLowerCase())
  if (match) {
    query.value = ''
    selectedId.value = match.id
  }
}

watch(() => props.focusRoleName, focusByName, { immediate: true })
watch(
  () => roles.roles.length,
  () => {
    if (props.focusRoleName && !selectedId.value) focusByName(props.focusRoleName)
  },
)
watch(
  () => selected.value?.id,
  () => {
    instructionsExpanded.value = false
    copied.value = false
  },
)

onUnmounted(() => {
  if (copyTimer !== null) clearTimeout(copyTimer)
})

function onSaved(role: Role): void {
  selectedId.value = role.id
}

function duplicateSelected(): void {
  const role = selected.value
  if (!role) return
  dialog.value = {
    template: {
      name: `${role.name} (${t('agents.roleCopySuffix')})`,
      description: role.description,
      instructions: role.instructions,
    },
  }
}

async function copyInstructions(): Promise<void> {
  const text = selected.value?.instructions?.trim()
  if (!text) return
  try {
    await navigator.clipboard.writeText(text)
    copied.value = true
    if (copyTimer !== null) clearTimeout(copyTimer)
    copyTimer = setTimeout(() => {
      copied.value = false
      copyTimer = null
    }, COPY_FEEDBACK_MS)
  } catch (error) {
    reportError(error)
  }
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
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-line/70 pb-2.5">
        <div class="relative w-56 max-w-full flex-1 sm:flex-initial">
          <UiIcon :icon="Search" :size="13" class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-faint" />
          <input
            v-model="query"
            type="text"
            :class="SEARCH_CLASSES"
            :aria-label="t('agents.roleSearchLabel')"
            :placeholder="t('agents.roleSearchLabel')"
            @keydown.esc.prevent="query = ''"
          />
          <button
            v-if="query"
            type="button"
            class="absolute right-1.5 top-1/2 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-sm text-muted hover:text-ink"
            :aria-label="t('common.cancel')"
            @click="query = ''"
          >
            <UiIcon :icon="X" :size="12" />
          </button>
        </div>
        <UiCreateButton @press="dialog = {}">{{ NEW_ROLE_LABEL }}</UiCreateButton>
      </div>

      <UiEmpty v-if="roles.roles.length === 0" class="py-6" :title="NO_ROLES_TEXT" :text="t('agents.guideRoles')">
        <template #action>
          <UiCreateButton @press="dialog = {}">{{ NEW_ROLE_LABEL }}</UiCreateButton>
        </template>
      </UiEmpty>
      <UiEmpty v-else-if="visibleRoles.length === 0" class="py-6" :title="NO_ROLES_TEXT">
        <template #action>
          <UiButton variant="quiet" size="sm" @press="query = ''">{{ t('agents.clearFilters') }}</UiButton>
        </template>
      </UiEmpty>
      <div v-else class="grid grid-cols-1 gap-1.5 @lg/page:grid-cols-2">
        <button
          v-for="role in visibleRoles"
          :key="role.id"
          type="button"
          :class="[ROW_BASE_CLASSES, selected?.id === role.id ? ROW_ACTIVE_CLASSES : ROW_INACTIVE_CLASSES]"
          :aria-pressed="selected?.id === role.id"
          @click="selectedId = role.id"
        >
          <span class="flex w-full min-w-0 items-center justify-between gap-1.5">
            <b :class="NAME_CLASSES">{{ role.name }}</b>
            <span class="flex shrink-0 items-center gap-1">
              <span
                v-if="isGlobalRole(role.id)"
                class="inline-flex items-center rounded-full bg-surface-2 px-1.5 py-0.5 text-micro font-medium text-muted"
                :title="t('orchestration.globalBadge')"
              >
                <UiIcon :icon="Globe" :size="10" />
              </span>
              <span
                v-if="agentsOfRole(role).length > 0"
                class="inline-flex items-center gap-0.5 rounded-full bg-surface-2 px-1.5 py-0.5 text-micro font-medium tabular-nums text-muted"
                :title="t('agents.roleUsedBy', { count: agentsOfRole(role).length }, agentsOfRole(role).length)"
              >
                <UiIcon :icon="Users" :size="10" />
                <span>{{ agentsOfRole(role).length }}</span>
              </span>
            </span>
          </span>
          <span class="truncate text-caption text-muted">{{ role.description || ROLE_EMPTY_DESCRIPTION }}</span>
        </button>
      </div>
    </div>

    <aside v-if="selected" :class="FICHA_CLASSES">
      <div class="flex flex-wrap items-start justify-between gap-2 border-b border-line pb-3">
        <div class="flex min-w-0 flex-1 flex-col gap-0.5">
          <div class="flex items-center gap-1.5">
            <b :class="NAME_CLASSES">{{ selected.name }}</b>
            <span
              v-if="isGlobalRole(selected.id)"
              class="inline-flex shrink-0 items-center gap-0.5 rounded-full bg-surface-2 px-1.5 py-0.5 text-micro font-medium text-muted"
            >
              <UiIcon :icon="Globe" :size="10" />
              <span>{{ t('orchestration.globalBadge') }}</span>
            </span>
          </div>
          <span class="text-caption text-muted">{{ selected.description || ROLE_EMPTY_DESCRIPTION }}</span>
        </div>
        <div class="flex shrink-0 items-center gap-1">
          <UiTooltip :text="t('agents.roleDuplicate')">
            <UiButton variant="quiet" size="sm" class="px-2" :aria-label="t('agents.roleDuplicate')" @press="duplicateSelected">
              <UiIcon :icon="Files" :size="13" />
            </UiButton>
          </UiTooltip>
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

      <div class="flex flex-col gap-1.5 border-b border-line/70 pb-3">
        <span class="text-tiny font-medium text-muted">
          {{
            selectedAgents.length > 0
              ? t('agents.roleUsedBy', { count: selectedAgents.length }, selectedAgents.length)
              : t('agents.roleUnused')
          }}
        </span>
        <div v-if="selectedAgents.length > 0" class="flex flex-wrap gap-1.5">
          <button
            v-for="agent in selectedAgents"
            :key="agent.id"
            type="button"
            class="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-line bg-surface-2/70 py-0.5 pl-1 pr-2 text-tiny font-medium text-ink transition-colors hover:border-graphite-soft hover:bg-hover"
            @click="emit('openAgent', agent.id)"
          >
            <AgentPortrait :who="agent.id" :size="18" />
            <span class="max-w-28 truncate">{{ agent.name }}</span>
            <UiIcon :icon="ArrowUpRight" :size="11" class="text-faint" />
          </button>
        </div>
        <p v-if="selectedAgents.length > 0" class="text-micro text-warn-text">
          {{ t('agents.roleDeleteInUseWarning', { count: selectedAgents.length }, selectedAgents.length) }}
        </p>
      </div>

      <div class="flex items-center justify-between gap-2">
        <span class="text-tiny font-medium text-muted">{{ t('agents.roleInstructions') }}</span>
        <UiButton
          v-if="selected.instructions.trim()"
          variant="quiet"
          size="sm"
          @press="copyInstructions"
        >
          <UiIcon :icon="copied ? Check : Copy" :size="12" :class="copied ? 'text-ok' : ''" />
          <span>{{ copied ? t('agents.roleCopied') : t('agents.roleCopyInstructions') }}</span>
        </UiButton>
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

    <RoleDialog v-if="dialog" :role="dialog.role" :template="dialog.template" @saved="onSaved" @close="dialog = null" />
  </div>
</template>
