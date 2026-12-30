<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { HAND_DRAWN_RADIUS, STICKY_INK_VARS } from '../../ui/handDrawn'
import { agentName } from './agents'
import AgentPortrait from './AgentPortrait.vue'
import PermissionActions from './PermissionActions.vue'
import type { VokiaPermission } from './eventTypes/permissionTypes'

// Selo carimbado à mão: raio irregular e traço da própria cor do botão.
const STAMP_CLASSES = `${HAND_DRAWN_RADIUS} border-[1.5px] border-current!`
const STICKY_CLASSES = `flex min-w-0 flex-1 basis-64 flex-wrap items-center gap-2 -rotate-1 rounded-sm bg-mark-yellow px-2.5 py-1 text-ink shadow-paper ${STICKY_INK_VARS}`

const PORTRAIT_SIZE = 20
// Os botões descem juntos para a segunda linha e, se ainda não couberem, quebram entre si.
const CONTROLS_CLASSES = 'ml-auto flex min-w-0 items-center gap-2'
const ACTIONS_CLASSES = 'min-w-0 shrink! flex-wrap justify-end'

defineProps<{ permissions: readonly VokiaPermission[] }>()
const emit = defineEmits<{ hide: [] }>()

const { t } = useI18n()
</script>

<template>
  <span v-if="permissions[0]" data-testid="permission-inline" :class="STICKY_CLASSES">
    <AgentPortrait :who="permissions[0].agent" :size="PORTRAIT_SIZE" emotion="atento" animated class="shrink-0" />
    <span class="min-w-0 flex-1 truncate text-label text-ink" :title="permissions[0].detail">
      {{ t('team.permissions.wants', { name: agentName(permissions[0].agent), detail: permissions[0].detail }) }}
    </span>
    <span v-if="permissions.length > 1" class="shrink-0 text-caption text-muted">
      {{ t('team.permissions.oneOf', { count: permissions.length }) }}
    </span>
    <span :class="CONTROLS_CLASSES">
      <PermissionActions :permission="permissions[0]" :class="ACTIONS_CLASSES" :button-class="STAMP_CLASSES" />
      <UiCloseButton compact class="-mr-1" :label="t('team.permissions.hideFromBar')" data-testid="permission-inline-hide" @press="emit('hide')" />
    </span>
  </span>
</template>
