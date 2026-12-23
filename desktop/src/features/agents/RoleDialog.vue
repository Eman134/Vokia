<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiField from '../../ui/UiField.vue'
import UiModal from '../../ui/UiModal.vue'
import UiTextarea from '../../ui/UiTextarea.vue'
import { useErrorBalloon } from '../balloon/useErrorBalloon'
import { CANCEL_LABEL, CREATE_LABEL, SAVE_LABEL } from './agentFormCopy'
import {
  ROLE_DESCRIPTION_LABEL,
  ROLE_DIALOG_EDIT_TITLE,
  ROLE_DIALOG_NEW_TITLE,
  ROLE_INSTRUCTIONS_LABEL,
  ROLE_NAME_LABEL,
} from './agentesCopy'
import GlobalScopeToggle from '../orchestration/GlobalScopeToggle.vue'
import { useGlobalCatalog } from '../orchestration/useGlobalCatalog'
import { useProjects } from '../projects/useProjects'
import type { Role } from './rolesApi'
import { useRoles } from './useRoles'
import { useRoster } from '../team/useRoster'

export interface RoleTemplate {
  name: string
  description: string
  instructions: string
}

const props = defineProps<{ role?: Role; template?: RoleTemplate }>()
const emit = defineEmits<{ saved: [role: Role]; close: [] }>()

const { t } = useI18n()
const roles = useRoles()
const roster = useRoster()
const projects = useProjects()
const globalCatalog = useGlobalCatalog()
const { reportError } = useErrorBalloon()

const name = ref(props.role?.name ?? props.template?.name ?? '')
const description = ref(props.role?.description ?? props.template?.description ?? '')
const instructions = ref(props.role?.instructions ?? props.template?.instructions ?? '')
const isGlobal = ref(props.role ? globalCatalog.isGlobal('role', projects.selected?.id, props.role.id) : false)
const submitting = ref(false)

function close(): void {
  if (submitting.value) return
  emit('close')
}

// Os agentes guardam o nome do papel só para exibição: o cadastro de agentes relê o nome novo depois de renomear.
async function updateRole(current: Role): Promise<Role> {
  const saved = await roles.update(current.id, { name: name.value, description: description.value, instructions: instructions.value })
  if (saved.name !== current.name) await roster.load()
  return saved
}

async function submit(): Promise<void> {
  if (submitting.value) return
  submitting.value = true
  try {
    const saved = props.role
      ? await updateRole(props.role)
      : await roles.create({ name: name.value, description: description.value, instructions: instructions.value })
    globalCatalog.setGlobal('role', projects.selected?.id, saved.id, isGlobal.value)
    submitting.value = false
    emit('saved', saved)
    emit('close')
  } catch (error) {
    reportError(error)
    submitting.value = false
  }
}
</script>

<template>
  <UiModal
    open
    size="lg"
    :title="role ? ROLE_DIALOG_EDIT_TITLE : ROLE_DIALOG_NEW_TITLE"
    @close="close()"
  >
    <fieldset :disabled="submitting" class="m-0 flex min-w-0 flex-col gap-4 border-0 p-0">
      <UiField v-model="name" :label="ROLE_NAME_LABEL" :placeholder="t('agents.roleNamePlaceholder')" />
      <UiField v-model="description" :label="ROLE_DESCRIPTION_LABEL" :placeholder="t('agents.roleDescriptionPlaceholder')" />
      <label class="flex flex-col gap-1.5">
        <span class="flex items-baseline justify-between gap-2 text-label font-medium text-muted">
          <span>{{ ROLE_INSTRUCTIONS_LABEL }}</span>
          <span class="font-mono text-tiny font-normal tabular-nums text-faint">{{ instructions.length }}</span>
        </span>
        <UiTextarea
          v-model="instructions"
          :rows="14"
          :placeholder="t('agents.roleInstructionsPlaceholder')"
          class="min-h-72 resize-y leading-relaxed"
        />
      </label>
      <GlobalScopeToggle
        v-model="isGlobal"
        :label="t('agents.roleGlobalLabel')"
        :hint="t('agents.roleGlobalHint')"
      />
    </fieldset>

    <template #footer>
      <UiButton variant="quiet" size="lg" @press="close()">{{ CANCEL_LABEL }}</UiButton>
      <UiButton variant="primary" size="lg" :disabled="submitting || name.trim() === ''" @press="submit()">
        {{ role ? SAVE_LABEL : CREATE_LABEL }}
      </UiButton>
    </template>
  </UiModal>
</template>
