import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { appTitle } from '@/config/env'
import '@/styles/global.css'
import { useAppearanceStore } from '@/stores/appearance'
import { useWorkspaceSettingsStore } from '@/stores/settings'
import { router } from '@/router'
import { applyDocumentTheme } from '@/theme/tokens'
import { useAuthStore } from '@/stores/auth'
import { configureAuthInterceptors } from '@/app/configure-http-auth'
import { configureAuthGuard } from '@/router/auth'

document.title = `租户管理 · ${appTitle}`
const app = createApp(App)
app.use(createPinia())
const auth = useAuthStore()
configureAuthInterceptors(auth, router)
configureAuthGuard(router, auth)
const appearance = useAppearanceStore()
appearance.initialize()
const settings = useWorkspaceSettingsStore()
settings.initialize()
app.use(router)
void router.isReady().then(() => {
  const initialVariant = router.currentRoute.value.meta.layout === 'auth' ? 'login' : 'workspace'
  applyDocumentTheme(appearance.resolvedTheme, initialVariant, settings.palette, settings.radius)
  app.mount('#app')
})
