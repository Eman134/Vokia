<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import UiField from '../../ui/UiField.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import ActivityRow from './ActivityRow.vue'
import { agentName } from './agents'
import type { VokiaPermission } from './events'
import PermissionActions from './PermissionActions.vue'
import { permissionRequestRow } from './permissionSummary'
import { usePermissionCountdown } from './usePermissionCountdown'

const { t } = useI18n()
const props = defineProps<{ permission: VokiaPermission; pendingCount: number }>()

const COUNT_CLASSES = 'shrink-0 text-caption text-muted'

const row = computed(() => permissionRequestRow(props.permission, agentName))
const name = computed(() => agentName(props.permission.agent))
const { label: countdown } = usePermissionCountdown(props.permission.expiresAt)
const approvals = computed(() => {
  const count = props.permission.approvedBefore
  if (count === 0) return t('team.permissions.firstTime')
  return t('team.permissions.approvedBefore', { count })
})

const open = ref(false)
const reason = ref('')
const detailsId = useId()
</script>

<template>
  <div role="region" data-testid="permission-card" :aria-label="t('team.permissions.asksPermission', { name })">
    <ul class="flex min-w-0 flex-col text-caption text-muted">
      <ActivityRow :row="row">
        <span v-if="pendingCount > 1" :class="COUNT_CLASSES">{{ t('team.permissions.oneOf', { count: pendingCount }) }}</span>
        <span class="shrink-0 font-mono text-tiny text-muted" data-testid="permission-countdown" :title="`${t('team.permissions.expiresIn')} ${countdown}`">
          {{ countdown }}
        </span>
        <button
          type="button"
          class="shrink-0 cursor-pointer text-muted hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :aria-label="t('team.permissions.detailsLabel')"
          :aria-expanded="open"
          :aria-controls="detailsId"
          @click="open = !open"
        >
          <span aria-hidden="true">{{ open ? '▾' : '▸' }}</span>
        </button>
        <PermissionActions :permission="permission" :reason="reason" class="ml-auto" />
        <template #details>
          <div v-if="open" :id="detailsId" class="flex flex-col gap-1 pl-5">
            <p>{{ t('team.permissions.expiresIn') }} {{ countdown }}</p>
            <p>{{ approvals }}</p>
            <p v-if="permission.suggestAlways" class="text-ink">{{ t('team.permissions.suggestAlways') }}</p>
            <div class="mt-1 max-w-md"><UiField v-model="reason" :label="t('team.permissions.reasonLabel')" /></div>
          </div>
        </template>
      </ActivityRow>
    </ul>
  </div>
</template>
