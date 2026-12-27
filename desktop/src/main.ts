import { createApp, h } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import ExternalTerminalApp from './features/terminal/ExternalTerminalApp.vue'
import { externalTerminalId } from './features/terminal/terminalWindow'
import { i18n, loadAppLanguage } from './i18n'
import { useTheme } from './features/theme/useTheme'
import { useAvatarProfiles } from './features/identities/useAvatarProfiles'
import { useUserProfile } from './features/profile/useUserProfile'
import { installWindowDropGuard } from './features/attachments/windowFileDrops'
import { installPageVisibilitySync } from './ui/pageVisibility'
import './styles/main.css'

async function bootstrap(): Promise<void> {
  const pinia = createPinia()
  await loadAppLanguage()
  await useTheme(pinia).load()
  await useAvatarProfiles(pinia).load()
  await useUserProfile(pinia).load()
  const terminalId = externalTerminalId()
  const root = terminalId ? { render: () => h(ExternalTerminalApp, { sessionId: terminalId }) } : App
  createApp(root).use(pinia).use(i18n).mount('#app')
}

installWindowDropGuard()
installPageVisibilitySync()
void bootstrap()
