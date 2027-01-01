import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { AUTH_SESSION_KEY, useAuthStore } from '@/stores/auth'
import {
  configureAuthGuard,
  resolveLoginRedirect,
  resolveWorkspaceDestination,
} from '@/router/auth'
import * as api from '@/api/auth'
import type { AccessTokens, LoginResponse, Workspace } from '@/types/login'

const workspaceUser = { id: '9007199254740993', name: 'jade' }
const platformWorkspace: Workspace = {
  id: 'platform',
  scope: 'PLATFORM',
  name: '平台管理中心',
}
const tenantWorkspace: Workspace = {
  id: 'tenant:1001',
  scope: 'TENANT',
  tenantId: '1001',
  name: '默认租户',
}
const allWorkspaces = [platformWorkspace, tenantWorkspace]
const session = (
  accessExpiresAt = Date.now() + 3600000,
  refreshExpiresAt = Date.now() + 1296000000,
  overrides: Record<string, unknown> = {},
) => ({
  user: workspaceUser,
  workspaces: allWorkspaces,
  defaultWorkspaceId: 'tenant:1001',
  selectedWorkspaceId: 'platform',
  accessToken: 'test-access',
  refreshToken: 'test-refresh',
  accessExpiresAt,
  refreshExpiresAt,
  ...overrides,
})
const makeRouter = (base = '/') =>
  createRouter({
    history: createMemoryHistory(base),
    routes: [
      { path: '/', redirect: '/tenants' },
      {
        path: '/tenants',
        name: 'tenants',
        component: {},
        meta: { workspaceScope: 'PLATFORM', permission: 'platform:tenant:read' },
      },
      {
        path: '/users',
        name: 'users',
        component: {},
        meta: { workspaceScope: 'PLATFORM', permission: 'platform:user:read' },
      },
      {
        path: '/roles',
        name: 'roles',
        component: {},
        meta: { workspaceScope: 'PLATFORM', permission: 'platform:role:read' },
      },
      { path: '/forbidden', name: 'forbidden', component: {} },
      {
        path: '/workspace',
        name: 'workspace-home',
        component: {},
        meta: { workspaceScope: 'TENANT', permission: 'iam:overview:read' },
      },
      {
        path: '/members',
        name: 'members',
        component: {},
        meta: { workspaceScope: 'TENANT', permission: 'iam:member:read' },
      },
      {
        path: '/tenant-roles',
        name: 'tenant-roles',
        component: {},
        meta: { workspaceScope: 'TENANT', permission: 'iam:role:read' },
      },
      { path: '/workspaces', name: 'workspaces', component: {}, meta: { layout: 'auth' } },
      { path: '/login', name: 'login', component: {}, meta: { layout: 'auth' } },
      { path: '/:pathMatch(.*)*', name: 'not-found', component: {} },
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
const loginResponse = (workspaces: Workspace[] = allWorkspaces): LoginResponse => ({
  token_type: 'Bearer',
  access_token: 'new-access',
  expires_in: 86400,
  refresh_token: 'test-refresh',
  refresh_expires_in: 1296000,
  user: workspaceUser,
  workspaces,
  defaultWorkspaceId:
    workspaces.find((workspace) => workspace.scope === 'TENANT')?.id ?? 'platform',
})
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

  it('已登录访问登录页始终跳工作空间首页，包括大小写、尾斜杠和返回参数', async () => {
    const { router } = setup(session())
    await router.push('/LOGIN/?redirect=/tenants')
    expect(router.currentRoute.value.fullPath).toBe('/tenants')
  })

  it('已登录且工作空间为租户时访问登录页进入租户工作空间首页', async () => {
    const { router } = setup(session(undefined, undefined, { selectedWorkspaceId: 'tenant:1001' }))
    await router.push('/login')
    expect(router.currentRoute.value.path).toBe('/workspace')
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

  it('多工作空间未选择时进入选择页并保留原目标', async () => {
    const { router } = setup(session(undefined, undefined, { selectedWorkspaceId: null }))
    await router.push('/tenants?tab=theme#palette')
    expect(router.currentRoute.value.path).toBe('/workspaces')
    expect(router.currentRoute.value.query.redirect).toBe('/tenants?tab=theme#palette')
    await router.push('/workspaces?redirect=/tenants')
    expect(router.currentRoute.value.path).toBe('/workspaces')
  })

  it('选择工作空间后选择页跳转到安全目标或对应范围首页', async () => {
    const { auth, router } = setup(session(undefined, undefined, { selectedWorkspaceId: null }))
    await auth.switchWorkspace('platform')
    await router.push('/workspaces?redirect=/users')
    expect(router.currentRoute.value.fullPath).toBe('/users')
    setActivePinia(createPinia())
    vi.spyOn(api, 'switchTenant').mockResolvedValue(
      loginResponse([platformWorkspace, tenantWorkspace]),
    )
    const next = setup(session(undefined, undefined, { selectedWorkspaceId: null }))
    await next.auth.switchWorkspace('tenant:1001')
    await next.router.push('/workspaces?redirect=/users')
    expect(next.router.currentRoute.value.path).toBe('/workspace')
  })

  it('无工作空间账号进入选择页展示空状态', async () => {
    const { router } = setup(
      session(undefined, undefined, {
        workspaces: [],
        defaultWorkspaceId: null,
        selectedWorkspaceId: null,
      }),
    )
    await router.push('/tenants')
    expect(router.currentRoute.value.path).toBe('/workspaces')
    await router.push('/workspaces')
    expect(router.currentRoute.value.path).toBe('/workspaces')
  })

  it('单工作空间会话未记录选择时自动选择并直接进入', async () => {
    const platform = setup(
      session(undefined, undefined, {
        workspaces: [platformWorkspace],
        defaultWorkspaceId: 'platform',
        selectedWorkspaceId: null,
      }),
    )
    await platform.router.push('/tenants')
    expect(platform.router.currentRoute.value.path).toBe('/tenants')
    expect(platform.auth.selectedWorkspaceId).toBe('platform')
    setActivePinia(createPinia())
    vi.spyOn(api, 'switchTenant').mockResolvedValue(loginResponse([tenantWorkspace]))
    const tenant = setup(
      session(undefined, undefined, {
        workspaces: [tenantWorkspace],
        defaultWorkspaceId: 'tenant:1001',
        selectedWorkspaceId: null,
      }),
    )
    await tenant.router.push('/workspace')
    expect(api.switchTenant).toHaveBeenCalledWith('1001', undefined)
    expect(tenant.router.currentRoute.value.path).toBe('/workspace')
    expect(tenant.auth.selectedWorkspaceId).toBe('tenant:1001')
  })

  it('租户工作空间只允许租户范围页面，平台页面回到租户首页', async () => {
    const { router } = setup(session(undefined, undefined, { selectedWorkspaceId: 'tenant:1001' }))
    await router.push('/tenants')
    expect(router.currentRoute.value.path).toBe('/workspace')
    await router.push('/')
    expect(router.currentRoute.value.path).toBe('/workspace')
    await router.push('/workspace')
    expect(router.currentRoute.value.path).toBe('/workspace')
  })

  it('登录成功后回到原页面，保留查询和锚点', async () => {
    vi.spyOn(api, 'submitLogin').mockResolvedValue(loginResponse([platformWorkspace]))
    const { auth, router } = setup()
    await router.push('/tenants?tab=theme#palette')
    await auth.login({ username: 'jade', password: 'test-only' }, new AbortController().signal)
    await router.replace(resolveLoginRedirect(router.currentRoute.value.query.redirect, router))
    expect(router.currentRoute.value.fullPath).toBe('/tenants?tab=theme#palette')
  })

  it('多工作空间登录后回到原目标前先进入选择页', async () => {
    vi.spyOn(api, 'submitLogin').mockResolvedValue(loginResponse(allWorkspaces))
    const { auth, router } = setup()
    await router.push('/tenants?tab=theme#palette')
    await auth.login({ username: 'jade', password: 'test-only' }, new AbortController().signal)
    await router.replace(resolveLoginRedirect(router.currentRoute.value.query.redirect, router))
    expect(router.currentRoute.value.path).toBe('/workspaces')
    expect(router.currentRoute.value.query.redirect).toBe('/tenants?tab=theme#palette')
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
      ...loginResponse([platformWorkspace]),
      access_token: 'other-access',
      refresh_token: 'other-refresh',
      user: { id: '9007199254740994', name: 'other' },
    })
    const { auth, router } = setup(session(Date.now() - 1000))
    const navigation = router.push('/tenants')
    await vi.waitFor(() => expect(refresh).toHaveBeenCalledOnce())
    await auth.login({ username: 'other', password: 'test-only' }, new AbortController().signal)
    completion.resolve({ token_type: 'Bearer', access_token: 'stale-access', expires_in: 86400 })
    await navigation
    expect(router.currentRoute.value.path).toBe('/tenants')
    expect(auth.displayName).toBe('other')
  })

  it('已下发权限码时受限页面重定向到首个可访问页面', async () => {
    const { router } = setup(
      session(undefined, undefined, {
        permissions: { platform: ['platform:user:read'] },
      }),
    )
    await router.push('/tenants')
    expect(router.currentRoute.value.path).toBe('/users')
    await router.push('/roles')
    expect(router.currentRoute.value.path).toBe('/users')
    await router.push('/users?page=2')
    expect(router.currentRoute.value.fullPath).toBe('/users?page=2')
  })

  it('没有任何页面权限时进入无访问权限页', async () => {
    const { router } = setup(session(undefined, undefined, { permissions: { platform: [] } }))
    await router.push('/tenants')
    expect(router.currentRoute.value.path).toBe('/forbidden')
    await router.push('/users')
    expect(router.currentRoute.value.path).toBe('/forbidden')
    await router.push('/')
    expect(router.currentRoute.value.path).toBe('/forbidden')
  })

  it('已登录访问登录页时进入首个有权访问的页面', async () => {
    const { router } = setup(
      session(undefined, undefined, {
        permissions: { platform: ['platform:role:read'] },
      }),
    )
    await router.push('/login')
    expect(router.currentRoute.value.path).toBe('/roles')
  })

  it('权限归属其他工作空间时不参与当前菜单与守卫过滤', async () => {
    const { router } = setup(
      session(undefined, undefined, {
        permissions: { 'tenant:1001': [] },
      }),
    )
    await router.push('/tenants')
    expect(router.currentRoute.value.path).toBe('/tenants')
  })

  it('租户工作空间按租户总览权限码放行，不受平台权限码影响', async () => {
    const { router } = setup(
      session(undefined, undefined, {
        selectedWorkspaceId: 'tenant:1001',
        permissions: { 'tenant:1001': ['iam:overview:read'] },
      }),
    )
    await router.push('/workspace')
    expect(router.currentRoute.value.path).toBe('/workspace')
    await router.push('/tenants')
    expect(router.currentRoute.value.path).toBe('/workspace')
  })

  it('租户空权限集合进入无访问权限页且不产生循环', async () => {
    const { router } = setup(
      session(undefined, undefined, {
        selectedWorkspaceId: 'tenant:1001',
        permissions: { 'tenant:1001': [] },
      }),
    )
    await router.push('/workspace')
    expect(router.currentRoute.value.path).toBe('/forbidden')
    await router.push('/members')
    expect(router.currentRoute.value.path).toBe('/forbidden')
    await router.push('/')
    expect(router.currentRoute.value.path).toBe('/forbidden')
  })

  it('仅有成员权限时租户首页进入成员管理', async () => {
    const { router } = setup(
      session(undefined, undefined, {
        selectedWorkspaceId: 'tenant:1001',
        permissions: { 'tenant:1001': ['iam:member:read'] },
      }),
    )
    await router.push('/workspace')
    expect(router.currentRoute.value.path).toBe('/members')
    await router.push('/tenant-roles')
    expect(router.currentRoute.value.path).toBe('/members')
  })

  it('租户成员管理按租户域读权限放行，缺失时回到概览', async () => {
    const { router } = setup(
      session(undefined, undefined, {
        selectedWorkspaceId: 'tenant:1001',
        permissions: { 'tenant:1001': ['iam:member:read'] },
      }),
    )
    await router.push('/members')
    expect(router.currentRoute.value.path).toBe('/members')

    setActivePinia(createPinia())
    const denied = setup(
      session(undefined, undefined, {
        selectedWorkspaceId: 'tenant:1001',
        permissions: { 'tenant:1001': ['iam:overview:read'] },
      }),
    ).router
    await denied.push('/members')
    expect(denied.currentRoute.value.path).toBe('/workspace')
  })

  it('租户角色管理按租户域读权限放行，缺失时回到概览', async () => {
    const { router } = setup(
      session(undefined, undefined, {
        selectedWorkspaceId: 'tenant:1001',
        permissions: { 'tenant:1001': ['iam:role:read'] },
      }),
    )
    await router.push('/tenant-roles')
    expect(router.currentRoute.value.path).toBe('/tenant-roles')

    setActivePinia(createPinia())
    const denied = setup(
      session(undefined, undefined, {
        selectedWorkspaceId: 'tenant:1001',
        permissions: { 'tenant:1001': ['iam:overview:read', 'iam:member:read'] },
      }),
    ).router
    await denied.push('/tenant-roles')
    expect(denied.currentRoute.value.path).toBe('/workspace')
  })

  it('选择页恢复的目标失去权限时转到可访问首页', async () => {
    const { auth, router } = setup(
      session(undefined, undefined, {
        selectedWorkspaceId: null,
        permissions: { platform: ['platform:tenant:read'] },
      }),
    )
    await auth.switchWorkspace('platform')
    await router.push('/workspaces?redirect=/roles')
    expect(router.currentRoute.value.path).toBe('/tenants')
  })

  it('从租户切回平台后按缓存的平台权限码过滤受限页面', async () => {
    const { auth, router } = setup(
      session(undefined, undefined, {
        selectedWorkspaceId: 'tenant:1001',
        permissions: {
          platform: ['platform:user:read'],
          'tenant:1001': ['iam:overview:read'],
        },
      }),
    )
    await router.push('/workspace')
    expect(router.currentRoute.value.path).toBe('/workspace')
    await auth.switchWorkspace('platform')
    expect(auth.permissions).toEqual(new Set(['platform:user:read']))
    await router.push('/tenants')
    expect(router.currentRoute.value.path).toBe('/users')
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
    '/workspaces',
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

describe('工作空间范围导航目标', () => {
  const router = makeRouter()
  it('平台工作空间允许多个平台页面目标', () => {
    expect(resolveWorkspaceDestination('/users?page=2#list', platformWorkspace, router)).toBe(
      '/users?page=2#list',
    )
  })
  it('租户工作空间访问平台页面或无效目标时回到租户首页', () => {
    expect(resolveWorkspaceDestination('/users', tenantWorkspace, router)).toBe('/workspace')
    expect(resolveWorkspaceDestination('https://external.invalid', tenantWorkspace, router)).toBe(
      '/workspace',
    )
    expect(resolveWorkspaceDestination('/workspace?tab=1', tenantWorkspace, router)).toBe(
      '/workspace?tab=1',
    )
    expect(resolveWorkspaceDestination('/members?status=removed', tenantWorkspace, router)).toBe(
      '/members?status=removed',
    )
  })
  it('平台目标不属于当前权限时回退首个可访问页面', () => {
    expect(
      resolveWorkspaceDestination(
        '/workspace',
        platformWorkspace,
        router,
        new Set(['platform:user:read']),
      ),
    ).toBe('/users')
    expect(resolveWorkspaceDestination('/workspace', platformWorkspace, router, null)).toBe(
      '/tenants',
    )
  })
})
