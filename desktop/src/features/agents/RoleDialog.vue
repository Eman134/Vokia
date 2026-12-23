<script setup lang="ts">
import { ref } from 'vue'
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

const props = defineProps<{ role?: Role }>()
const emit = defineEmits<{ saved: [role: Role]; close: [] }>()

const roles = useRoles()
const roster = useRoster()
const projects = useProjects()
const globalCatalog = useGlobalCatalog()
const { reportError } = useErrorBalloon()

const name = ref(props.role?.name ?? '')
const description = ref(props.role?.description ?? '')
const instructions = ref(props.role?.instructions ?? '')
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
      <UiField v-model="name" :label="ROLE_NAME_LABEL" />
      <UiField v-model="description" :label="ROLE_DESCRIPTION_LABEL" />
      <label class="flex flex-col gap-1.5">
        <span class="text-label font-medium text-muted">{{ ROLE_INSTRUCTIONS_LABEL }}</span>
        <UiTextarea v-model="instructions" :rows="14" class="min-h-72 resize-y leading-relaxed" />
      </label>
      <GlobalScopeToggle
        v-model="isGlobal"
        label="Role global (todos os projetos)"
        hint="Quando ativo, esta role fica disponível em qualquer projeto."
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
