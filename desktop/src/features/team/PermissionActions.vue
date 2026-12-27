<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import type { VokiaPermission } from './events'
import { useFeed } from './useFeed'

const props = withDefaults(defineProps<{ permission: VokiaPermission; reason?: string; buttonClass?: string }>(), {
  reason: '',
  buttonClass: '',
})

const PERMISSION_REASON_MAX_CHARS = 500
const SWAY_CLASSES = 'inline-flex motion-safe:animate-permission-sway'

const { t } = useI18n()
const feed = useFeed()

function rootTitle(rootCommand: string): string {
  return t('team.permissions.rootTitle', { cmd: rootCommand })
}

function deny(): void {
  const reason = Array.from(props.reason.trim()).slice(0, PERMISSION_REASON_MAX_CHARS).join('')
  void feed.decidePermission(props.permission.id, false, false, reason === '' ? undefined : reason)
}
</script>

<template>
  <span class="flex shrink-0 items-center gap-1.5">
    <UiButton :class="buttonClass" variant="approve" size="sm" @press="feed.decidePermission(permission.id, true)">
      {{ t('team.permissions.allow') }}
    </UiButton>
    <span :class="permission.suggestAlways && SWAY_CLASSES">
      <UiButton
        :class="buttonClass"
        variant="quiet"
        size="sm"
        :title="t('team.permissions.alwaysTitle')"
        @press="feed.decidePermission(permission.id, true, true)"
      >
        {{ t('team.permissions.always') }}
      </UiButton>
    </span>
    <UiButton
      v-if="permission.rootCommand"
      :class="buttonClass"
      variant="quiet"
      size="sm"
      :title="rootTitle(permission.rootCommand)"
      @press="feed.decidePermission(permission.id, true, true, undefined, true)"
    >
      {{ t('team.permissions.rootCommand', { cmd: permission.rootCommand }) }}
    </UiButton>
    <UiButton :class="buttonClass" variant="danger" size="sm" @press="deny">{{ t('team.permissions.deny') }}</UiButton>
  </span>
</template>
