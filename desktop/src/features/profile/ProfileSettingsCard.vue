<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UserAvatar from './UserAvatar.vue'
import UserProfileForm from './UserProfileForm.vue'
import { useProfileDraft } from './useProfileDraft'
import { useUserProfile } from './useUserProfile'

const AVATAR_SIZE = 40
const CARD_CLASSES = 'flex flex-col gap-4 rounded-md border border-line bg-surface p-4'

const { t } = useI18n()
const profile = useUserProfile()
const draft = useProfileDraft()
const editing = ref(false)

function edit(): void {
  draft.begin()
  editing.value = true
}

async function save(): Promise<void> {
  if (await draft.submit()) editing.value = false
}
</script>

<template>
  <section :class="CARD_CLASSES" data-testid="profile-row" :aria-label="t('settings.yourProfile')">
    <div class="flex items-center gap-3">
      <UserAvatar :size="AVATAR_SIZE" />
      <div class="flex min-w-0 flex-1 flex-col">
        <span class="text-label text-muted">{{ t('settings.yourProfile') }}</span>
        <b class="truncate text-control text-ink" :title="profile.displayName">{{ profile.displayName }}</b>
      </div>
      <UiButton v-if="!editing" variant="quiet" size="lg" @press="edit">{{ t('common.edit') }}</UiButton>
    </div>
    <template v-if="editing">
      <UserProfileForm />
      <div class="flex justify-end gap-2">
        <UiButton variant="quiet" size="lg" @press="editing = false">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="primary" size="lg" :disabled="!draft.valid || draft.saving" @press="save">{{ t('common.save') }}</UiButton>
      </div>
    </template>
  </section>
</template>
