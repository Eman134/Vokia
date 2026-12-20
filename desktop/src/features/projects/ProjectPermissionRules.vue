<script setup lang="ts">
import { onMounted, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiField from '../../ui/UiField.vue'
import { addProjectCommandRule } from '../permissions/commandAllowlistApi'
import { deletePermissionRule, listPermissionRules, type PermissionRule } from './projectsApi'

const props = defineProps<{ projectId: number }>()
const { t } = useI18n()

const RULE_CLASSES = 'flex items-center gap-2 rounded-md border border-line bg-surface-2 px-2.5 py-1.5'

const titleId = useId()
const rules = ref<PermissionRule[]>([])
const error = ref<string | null>(null)
const draft = ref('')

function formatLastUsed(rule: PermissionRule): string {
  const ts = rule.lastUsedAt ?? rule.createdAt
  if (!ts) return t('projects.permissionRules.noRecord')
  const ms = ts > 10_000_000_000 ? ts : ts * 1000
  const diffMin = Math.max(0, Math.floor((Date.now() - ms) / 60_000))
  const prefix = rule.lastUsedAt
    ? t('projects.permissionRules.lastUsed')
    : t('projects.permissionRules.created')
  if (diffMin < 1) return t('projects.permissionRules.timeNow', { prefix })
  if (diffMin < 60) return t('projects.permissionRules.timeMinutes', { prefix, count: diffMin })
  const diffH = Math.floor(diffMin / 60)
  if (diffH < 24) return t('projects.permissionRules.timeHours', { prefix, count: diffH })
  const diffD = Math.floor(diffH / 24)
  return t('projects.permissionRules.timeDays', { prefix, count: diffD })
}

async function load(): Promise<void> {
  try {
    rules.value = await listPermissionRules(props.projectId)
  } catch (cause) {
    error.value = String(cause)
  }
}

async function remove(rule: PermissionRule): Promise<void> {
  try {
    await deletePermissionRule(props.projectId, rule)
    rules.value = rules.value.filter((item) => item !== rule)
  } catch (cause) {
    error.value = String(cause)
  }
}

async function add(): Promise<void> {
  const command = draft.value.trim()
  if (command === '') return
  try {
    await addProjectCommandRule(props.projectId, command)
    draft.value = ''
    error.value = null
    await load()
  } catch (cause) {
    error.value = String(cause)
  }
}

onMounted(load)
</script>

<template>
  <section class="flex flex-col gap-2" data-testid="permission-rules" :aria-labelledby="titleId">
    <div>
      <h3 :id="titleId" class="text-label font-medium text-muted">
        {{ t('projects.permissionRules.label') }}
        <span v-if="rules.length > 0" class="tabular-nums text-faint">· {{ rules.length }}</span>
      </h3>
      <p class="text-meta text-muted">{{ t('projects.permissionRules.subtitle') }}</p>
    </div>
    <form class="flex items-end gap-2" @submit.prevent="add">
      <div class="min-w-0 flex-1">
        <UiField v-model="draft" mono :label="t('projects.permissionRules.addLabel')" :placeholder="t('projects.permissionRules.addPlaceholder')" />
      </div>
      <UiButton variant="quiet" size="lg" :disabled="draft.trim() === ''" @press="add">{{ t('projects.permissionRules.add') }}</UiButton>
    </form>
    <p v-if="error" role="alert" class="text-caption text-danger">{{ error }}</p>
    <p
      v-if="rules.length === 0"
      class="rounded-md border border-dashed border-line px-3 py-2.5 text-caption text-muted"
    >
      {{ t('projects.permissionRules.emptyText') }}
    </p>
    <ul v-else class="flex flex-col gap-1.5">
      <li v-for="rule in rules" :key="`${rule.tool}:${rule.command}`" :class="RULE_CLASSES">
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-1.5">
            <span class="shrink-0 text-caption font-semibold text-ink">{{ rule.tool }}</span>
            <code class="min-w-0 flex-1 truncate font-mono text-meta text-muted" :title="rule.command">{{ rule.command }}</code>
          </div>
          <p class="text-tiny text-muted tabular-nums">{{ formatLastUsed(rule) }}</p>
        </div>
        <UiConfirm
          :label="t('projects.permissionRules.removeLabel')"
          :message="t('projects.permissionRules.removeMessage')"
          :confirm-label="t('projects.permissionRules.removeConfirm')"
          @confirm="remove(rule)"
        />
      </li>
    </ul>
  </section>
</template>
