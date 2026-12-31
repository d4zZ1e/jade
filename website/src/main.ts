import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { appTitle } from '@/config/env'
import '@/styles/global.css'
import { useAppearanceStore } from '@/stores/appearance'
import { useWorkspaceSettingsStore } from '@/stores/settings'
import { router } from '@/router'
import { applyDocumentTheme } from '@/theme/tokens'

document.title = `开发起点 · ${appTitle}`
const app = createApp(App)
app.use(createPinia())
const appearance = useAppearanceStore()
appearance.initialize()
const settings = useWorkspaceSettingsStore()
settings.initialize()
app.use(router)
const initialVariant =
  router.resolve(router.options.history.location).meta.layout === 'auth' ? 'login' : 'workspace'
applyDocumentTheme(appearance.resolvedTheme, initialVariant, settings.palette, settings.radius)
void router.isReady().then(() => app.mount('#app'))
