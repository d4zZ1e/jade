import type { Router } from 'vue-router'
import type { useAuthStore } from '@/stores/auth'
import { configureHttpAuth } from '@/api/client'
import { loginLocation } from '@/router/auth'

// 在 Pinia 与 Router 创建后绑定，HTTP 模块不直接依赖 Store 或 Router。
export const configureAuthInterceptors = (
  auth: ReturnType<typeof useAuthStore>,
  router: Pick<Router, 'currentRoute' | 'replace'>,
) => {
  let redirecting: ReturnType<Router['replace']> | undefined
  return configureHttpAuth({
    getSessionVersion: auth.getSessionVersion,
    getAccessToken: auth.getAccessToken,
    refreshSession: auth.refreshSession,
    onSessionExpired: async (version) => {
      if (auth.getSessionVersion() !== version) return
      auth.logout()
      if (router.currentRoute.value.path === '/login') return
      redirecting ??= router
        .replace(loginLocation(router.currentRoute.value.fullPath))
        .finally(() => {
          redirecting = undefined
        })
      await redirecting
    },
  })
}
