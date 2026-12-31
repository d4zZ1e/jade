import { DEFAULT_WORKSPACE_PATH } from '@/router/navigation'
import type { Router } from 'vue-router'
import type { useAuthStore } from '@/stores/auth'

export const loginLocation = (redirect: string) => ({
  path: '/login',
  query: { redirect },
  replace: true,
})

const hasUnsafeCharacters = (value: string) =>
  Array.from(value).some((character) => {
    const code = character.charCodeAt(0)
    return character === '\\' || code < 32 || code === 127
  })

// 只允许应用内绝对路径；拒绝外站、反斜杠及回到登录页的循环。
export const resolveLoginRedirect = (value: unknown, router: Pick<Router, 'resolve'>): string => {
  if (typeof value !== 'string' || !value.startsWith('/') || value.startsWith('//'))
    return DEFAULT_WORKSPACE_PATH
  if (hasUnsafeCharacters(value)) return DEFAULT_WORKSPACE_PATH
  try {
    const path = decodeURIComponent(value.split(/[?#]/)[0]!)
    if (path.startsWith('//') || hasUnsafeCharacters(path)) return DEFAULT_WORKSPACE_PATH
    const target = new URL(value, 'https://jade.invalid')
    if (target.origin !== 'https://jade.invalid') return DEFAULT_WORKSPACE_PATH
    const normalizedPath = decodeURIComponent(target.pathname)
    if (normalizedPath.startsWith('//') || hasUnsafeCharacters(normalizedPath))
      return DEFAULT_WORKSPACE_PATH
    const resolved = router.resolve(`${target.pathname}${target.search}${target.hash}`)
    return resolved.name === 'login' ? DEFAULT_WORKSPACE_PATH : resolved.fullPath
  } catch {
    return DEFAULT_WORKSPACE_PATH
  }
}

export const configureAuthGuard = (
  router: Router,
  auth: Pick<ReturnType<typeof useAuthStore>, 'getAccessToken' | 'getSessionVersion'>,
) =>
  router.beforeEach(async (to) => {
    let token: string | null
    // 等待期间若发生退出或新登录，使用最新会话重新判定。
    for (;;) {
      const version = auth.getSessionVersion()
      try {
        token = await auth.getAccessToken()
      } catch {
        token = null
      }
      if (version === auth.getSessionVersion()) break
    }
    if (to.name === 'login') return token ? { path: DEFAULT_WORKSPACE_PATH, replace: true } : true
    return token ? true : loginLocation(to.fullPath)
  })
