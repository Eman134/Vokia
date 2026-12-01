import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { i18n, loadAppLanguage } from './i18n'
import { useTheme } from './features/theme/useTheme'
import { useAvatarProfiles } from './features/identities/useAvatarProfiles'
import { useUserProfile } from './features/profile/useUserProfile'
import './styles/main.css'

async function bootstrap(): Promise<void> {
  const pinia = createPinia()
  await loadAppLanguage()
  await useTheme(pinia).load()
  await useAvatarProfiles(pinia).load()
  await useUserProfile(pinia).load()
  createApp(App).use(pinia).use(i18n).mount('#app')
}

void bootstrap()
