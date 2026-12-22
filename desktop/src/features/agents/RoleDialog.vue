<script setup lang="ts">
import { nextTick, onMounted, ref, useId } from 'vue'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiField from '../../ui/UiField.vue'
import { useErrorBalloon } from '../balloon/useErrorBalloon'
import { trapFocus } from '../backlog/dialogFocus'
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

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
const props = defineProps<{ role?: Role }>()
const emit = defineEmits<{ saved: [role: Role]; close: [] }>()

const roles = useRoles()
const roster = useRoster()
const projects = useProjects()
const globalCatalog = useGlobalCatalog()
const { reportError } = useErrorBalloon()
const titleId = useId()
const dialog = ref<HTMLElement>()
const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null

const name = ref(props.role?.name ?? '')
const description = ref(props.role?.description ?? '')
const instructions = ref(props.role?.instructions ?? '')
const isGlobal = ref(props.role ? globalCatalog.isGlobal('role', projects.selected?.id, props.role.id) : false)
const submitting = ref(false)

const TEXTAREA_CLASSES =
  `min-h-72 w-full min-w-0 resize-y rounded-md border border-line bg-surface px-3 py-2 text-control leading-relaxed text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`

function focusFirst(): void {
  dialog.value?.querySelector<HTMLElement>('input, textarea')?.focus()
}

function close(): void {
  if (submitting.value) return
  previousFocus?.focus()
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
    previousFocus?.focus()
    emit('saved', saved)
    emit('close')
  } catch (error) {
    reportError(error)
    submitting.value = false
    await nextTick()
    focusFirst()
  }
}

onMounted(focusFirst)
</script>

<template>
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4" @click.self="close()">
    <section
      ref="dialog"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      class="relative flex max-h-[90vh] w-full max-w-3xl flex-col gap-4 overflow-y-auto rounded-md border border-line bg-surface p-6 shadow-paper"
      @keydown.esc.stop="close()"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <UiCloseButton class="absolute right-3 top-3 z-10" @press="close()" />
      <h2 :id="titleId" class="text-control font-bold text-ink">
        {{ role ? ROLE_DIALOG_EDIT_TITLE : ROLE_DIALOG_NEW_TITLE }}
      </h2>
      <fieldset :disabled="submitting" class="m-0 flex min-w-0 flex-col gap-4 border-0 p-0">
        <UiField v-model="name" :label="ROLE_NAME_LABEL" />
        <UiField v-model="description" :label="ROLE_DESCRIPTION_LABEL" />
        <label class="flex flex-col gap-1.5">
          <span class="text-label font-medium text-muted">{{ ROLE_INSTRUCTIONS_LABEL }}</span>
          <textarea v-model="instructions" :class="TEXTAREA_CLASSES" rows="14" />
        </label>
        <GlobalScopeToggle
          v-model="isGlobal"
          label="Role global (todos os projetos)"
          hint="Quando ativo, esta role fica disponível em qualquer projeto."
        />
      </fieldset>
      <div class="flex justify-end gap-2">
        <UiButton variant="quiet" size="lg" @press="close()">{{ CANCEL_LABEL }}</UiButton>
        <UiButton variant="primary" size="lg" :disabled="submitting || name.trim() === ''" @press="submit()">
          {{ role ? SAVE_LABEL : CREATE_LABEL }}
        </UiButton>
      </div>
    </section>
  </div>
</template>
