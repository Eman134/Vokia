<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiField from '../../../ui/UiField.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import AvatarPicker from '../../identities/AvatarPicker.vue'
import { AVATAR_LABEL, NAME_LABEL, NO_ROLES_HINT, ROLE_LABEL } from '../agentFormCopy'
import { useRoles } from '../useRoles'
import { SECTION_CLASSES, SECTION_TITLE_CLASSES, LABEL_CLASSES } from './formClasses'
import type { AgentForm } from './useAgentForm'

const DESCRIPTION_MAX_LENGTH = 500

const props = defineProps<{ form: AgentForm; avatarName: string; idPrefix: string }>()
const emit = defineEmits<{ submit: [] }>()
const { t } = useI18n()
const roles = useRoles()
const form = props.form
const avatarLabelId = `${props.idPrefix}-avatar`

const roleOptions = computed(() => {
  const options = roles.roles.map((candidate) => ({ label: candidate.name, value: candidate.name }))
  // Papel de agente antigo que ainda não está no cadastro continua visível para não ser perdido ao salvar.
  const current = form.role.value
  if (current !== '' && !options.some((option) => option.value === current)) options.push({ label: current, value: current })
  return options
})
</script>

<template>
  <section :class="SECTION_CLASSES">
    <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.form.identitySection') }}</h3>
    <p v-if="form.choice.isBuiltin" class="text-caption text-muted">{{ t('agents.form.builtinIdentityHint') }}</p>
    <template v-else>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2" @keydown.enter.prevent="emit('submit')">
        <UiField v-model="form.name.value" :label="NAME_LABEL" />
        <label class="flex flex-col gap-1.5">
          <span :class="LABEL_CLASSES">{{ ROLE_LABEL }}</span>
          <UiSelect v-model="form.role.value" :options="roleOptions" :label="ROLE_LABEL" :placeholder="t('agents.form.rolePlaceholder')" />
        </label>
      </div>
      <p v-if="roleOptions.length === 0" class="text-caption text-muted">{{ NO_ROLES_HINT }}</p>

      <div @keydown.enter.prevent="emit('submit')">
        <UiField v-model="form.title.value" :label="t('agents.form.titleLabel')" :placeholder="t('agents.titlePlaceholder')" />
      </div>

      <label class="flex flex-col gap-1.5">
        <span class="flex items-center justify-between gap-2">
          <span :class="LABEL_CLASSES">{{ t('agents.form.descriptionLabel') }}</span>
          <span class="text-tiny tabular-nums text-faint">{{ form.description.value.length }}/{{ DESCRIPTION_MAX_LENGTH }}</span>
        </span>
        <textarea
          v-model="form.description.value"
          rows="2"
          :maxlength="DESCRIPTION_MAX_LENGTH"
          :placeholder="t('agents.descriptionPlaceholder')"
          :class="['w-full min-w-0 resize-y rounded-md border border-line bg-surface px-3 py-2 text-control text-ink placeholder:text-faint', INK_FOCUS_CLASSES]"
        />
      </label>

      <div class="flex flex-col gap-2">
        <div class="flex items-center justify-between gap-2">
          <span :id="avatarLabelId" :class="LABEL_CLASSES">{{ AVATAR_LABEL }}</span>
          <span class="text-tiny font-medium text-muted">{{ avatarName }}</span>
        </div>
        <AvatarPicker v-model="form.avatar.value" :label-id="avatarLabelId" :unavailable="form.avatarOwners.value" />
      </div>
    </template>
  </section>
</template>
