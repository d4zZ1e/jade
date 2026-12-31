import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { AUTH_SESSION_KEY, useAuthStore } from '@/stores/auth'
import { configureAuthGuard, resolveLoginRedirect } from '@/router/auth'
import * as api from '@/api/auth'
import type { AccessTokens } from '@/types/login'

const session = (
  accessExpiresAt = Date.now() + 3600000,
  refreshExpiresAt = Date.now() + 1296000000,
) => ({
  authContext: {
    user_id: '9007199254740993',
    username: 'jade',
    display_name: null,
    is_platform_admin: false,
    current_tenant_id: null,
    tenants: [{ id: '1001', code: 'default', name: '默认租户' }],
  },
  accessToken: 'test-access',
  refreshToken: 'test-refresh',
  accessExpiresAt,
  refreshExpiresAt,
})
const makeRouter = (base = '/') =>
  createRouter({
    history: createMemoryHistory(base),
    routes: [
      { path: '/', redirect: '/tenants' },
      { path: '/tenants', component: {} },
      { path: '/login', name: 'login', component: {}, meta: { layout: 'auth' } },
      { path: '/:pathMatch(.*)*', component: {} },
    ],
  })
const setup = (stored?: unknown, base = '/') => {
  if (stored !== undefined) sessionStorage.setItem(AUTH_SESSION_KEY, JSON.stringify(stored))
  const auth = useAuthStore()
  const router = makeRouter(base)
  configureAuthGuard(router, auth)
  return { auth, router }
}
const defer = <T>() => {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { resolve, promise }
}
beforeEach(() => {
  sessionStorage.clear()
  setActivePinia(createPinia())
})

describe('路由登录守卫', () => {
  it.each(['/tenants?tab=theme#palette', '/tenants', '/missing?source=test#details'])(
    '未登录访问 %s 转到登录并保存完整地址',
    async (target) => {
      const { router } = setup()
      await router.push(target)
      expect(router.currentRoute.value.path).toBe('/login')
      expect(router.currentRoute.value.query.redirect).toBe(target)
    },
  )

  it('根地址进入租户管理，访客保留最终目标', async () => {
    const { router } = setup()
    await router.push('/')
    expect(router.currentRoute.value.query.redirect).toBe('/tenants')
    setActivePinia(createPinia())
    const loggedIn = setup(session()).router
    await loggedIn.push('/')
    expect(loggedIn.currentRoute.value.path).toBe('/tenants')
  })

  it('未登录可访问和刷新登录地址，返回参数不产生递归跳转', async () => {
    const { router } = setup()
    await router.push('/login?redirect=/tenants')
    expect(router.currentRoute.value.name).toBe('login')
    expect(router.currentRoute.value.query.redirect).toBe('/tenants')
  })

  it('已登录访问登录页始终跳首页，包括大小写、尾斜杠和返回参数', async () => {
    const { router } = setup(session())
    await router.push('/LOGIN/?redirect=/tenants')
    expect(router.currentRoute.value.fullPath).toBe('/tenants')
  })

  it('已登录直达工作台保持原查询与锚点，不额外刷新令牌', async () => {
    const refresh = vi.spyOn(api, 'refreshAccessToken')
    const { router } = setup(session())
    await router.push('/tenants?tab=theme#palette')
    expect(router.currentRoute.value.fullPath).toBe('/tenants?tab=theme#palette')
    expect(refresh).not.toHaveBeenCalled()
  })

  it('有效 Refresh Token 可在导航前恢复过期的 Access Token', async () => {
    const refresh = vi
      .spyOn(api, 'refreshAccessToken')
      .mockResolvedValue({ token_type: 'Bearer', access_token: 'new-access', expires_in: 86400 })
    const { auth, router } = setup(session(Date.now() - 1000))
    await router.push('/tenants')
    expect(router.currentRoute.value.path).toBe('/tenants')
    expect(refresh).toHaveBeenCalledExactlyOnceWith('test-refresh')
    expect(await auth.getAccessToken()).toBe('new-access')
  })

  it.each([401, 503])('导航刷新失败 %s 时清除会话并保留原页', async (status) => {
    vi.spyOn(api, 'refreshAccessToken').mockRejectedValue(
      Object.assign(new Error('refresh failed'), { status }),
    )
    const { auth, router } = setup(session(Date.now() - 1000))
    await router.push('/tenants?tab=theme#palette')
    expect(router.currentRoute.value.path).toBe('/login')
    expect(router.currentRoute.value.query.redirect).toBe('/tenants?tab=theme#palette')
    expect(auth.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it.each([{}, session(1, 1)])('损坏或完全过期的会话不放行', async (stored) => {
    const { router } = setup(stored)
    await router.push('/tenants')
    expect(router.currentRoute.value.path).toBe('/login')
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it('登录成功后回到原页面，保留查询和锚点', async () => {
    vi.spyOn(api, 'submitLogin').mockResolvedValue({
      token_type: 'Bearer',
      access_token: 'new-access',
      expires_in: 86400,
      refresh_token: 'test-refresh',
      refresh_expires_in: 1296000,
      auth_context: session().authContext,
    })
    const { auth, router } = setup()
    await router.push('/tenants?tab=theme#palette')
    await auth.login({ username: 'jade', password: 'test-only' }, new AbortController().signal)
    await router.replace(resolveLoginRedirect(router.currentRoute.value.query.redirect, router))
    expect(router.currentRoute.value.fullPath).toBe('/tenants?tab=theme#palette')
  })

  it('守卫等待刷新时退出，旧结果不能放行工作台', async () => {
    const completion = defer<AccessTokens>()
    const refresh = vi.spyOn(api, 'refreshAccessToken').mockReturnValue(completion.promise)
    const { auth, router } = setup(session(Date.now() - 1000))
    const navigation = router.push('/tenants')
    await vi.waitFor(() => expect(refresh).toHaveBeenCalledOnce())
    auth.logout()
    completion.resolve({ token_type: 'Bearer', access_token: 'stale-access', expires_in: 86400 })
    await navigation
    expect(router.currentRoute.value.path).toBe('/login')
    expect(auth.hasSession).toBe(false)
  })

  it('守卫等待刷新时发生新登录，按新会话决定而不误跳登录', async () => {
    const completion = defer<AccessTokens>()
    const refresh = vi.spyOn(api, 'refreshAccessToken').mockReturnValue(completion.promise)
    vi.spyOn(api, 'submitLogin').mockResolvedValue({
      token_type: 'Bearer',
      access_token: 'other-access',
      expires_in: 86400,
      refresh_token: 'other-refresh',
      refresh_expires_in: 1296000,
      auth_context: { ...session().authContext, username: 'other' },
    })
    const { auth, router } = setup(session(Date.now() - 1000))
    const navigation = router.push('/tenants')
    await vi.waitFor(() => expect(refresh).toHaveBeenCalledOnce())
    await auth.login({ username: 'other', password: 'test-only' }, new AbortController().signal)
    completion.resolve({ token_type: 'Bearer', access_token: 'stale-access', expires_in: 86400 })
    await navigation
    expect(router.currentRoute.value.path).toBe('/tenants')
    expect(auth.username).toBe('other')
  })

  it('子路径部署使用 Router 内部地址保存返回目标', async () => {
    const { router } = setup(undefined, '/jade/')
    await router.push('/tenants?tab=theme#palette')
    expect(router.currentRoute.value.query.redirect).toBe('/tenants?tab=theme#palette')
    expect(router.resolve('/login').href).toBe('/jade/login')
  })
})

describe('安全的登录返回地址', () => {
  it.each([
    undefined,
    null,
    '',
    ['/tenants', '/tenants'],
    'https://example.com',
    '//example.com',
    '/\\example.com',
    '/%5cexample.com',
    '/%2fexample.com',
    'javascript:alert(1)',
    '/login',
    '/LOGIN/?redirect=/tenants',
    '/tenants/../login',
    '/tenants/..//external.invalid',
    '/%2e%2e//external.invalid',
    '/%ZZ',
    '/\n/tenants',
  ])('非法或循环目标 %j 回退首页', (value) => {
    expect(resolveLoginRedirect(value, makeRouter())).toBe('/tenants')
  })
  it.each([
    '/tenants?tab=theme#palette',
    '/tenants?q=https%3A%2F%2Fexample.com#motion',
    '/missing',
    '/#welcome',
  ])('允许应用内地址 %s', (value) => {
    expect(resolveLoginRedirect(value, makeRouter())).toBe(value)
  })
})
