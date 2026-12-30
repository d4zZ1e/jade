import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { appTitle } from '@/config/env'
import '@/styles/global.css'
import { useAppearanceStore } from '@/stores/appearance'
import { router } from '@/router'
import { applyDocumentTheme } from '@/theme/tokens'

document.title = `开发起点 · ${appTitle}`
const app = createApp(App)
app.use(createPinia())
const appearance = useAppearanceStore()
appearance.initialize()
applyDocumentTheme(appearance.resolvedTheme)
app.use(router)
app.mount('#app')
