import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import * as api from '@/api/auth'
import { AUTH_SESSION_KEY, useAuthStore } from '@/stores/auth'
import type { AccessTokens, LoginResponse, Workspace } from '@/types/login'

const credentials = { username: ' jade ', password: 'test value' }
const workspaceUser = { id: '9007199254740993', name: 'jade' }
const platformWorkspace: Workspace = {
  id: 'platform',
  scope: 'PLATFORM',
  name: '平台管理中心',
}
const firstTenant: Workspace = {
  id: 'tenant:1001',
  scope: 'TENANT',
  tenantId: '1001',
  name: '默认租户',
}
const secondTenant: Workspace = {
  id: 'tenant:2001',
  scope: 'TENANT',
  tenantId: '2001',
  name: '团队租户',
}
const multipleWorkspaces: Workspace[] = [firstTenant, secondTenant]
const responseWith = (
  workspaces: Workspace[],
  overrides: Partial<LoginResponse> = {},
): LoginResponse => ({
  token_type: 'Bearer',
  access_token: 'test-access',
  expires_in: 86400,
  refresh_token: 'test-refresh',
  refresh_expires_in: 1296000,
  user: workspaceUser,
  workspaces,
  defaultWorkspaceId: workspaces.find((workspace) => workspace.scope === 'TENANT')?.id ?? null,
  ...overrides,
})
const loginResponse = responseWith(multipleWorkspaces)
const defer = <T>() => {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { resolve, promise }
}
const login = async (response: LoginResponse = loginResponse) => {
  vi.spyOn(api, 'submitLogin').mockResolvedValue(response)
  const auth = useAuthStore()
  await auth.login(credentials, new AbortController().signal)
  return auth
}
beforeEach(() => {
  sessionStorage.clear()
  localStorage.clear()
  setActivePinia(createPinia())
  vi.useFakeTimers()
  vi.setSystemTime(new Date('2026-12-31T00:00:00Z'))
})
afterEach(() => vi.useRealTimers())

describe('登录会话', () => {
  it('多个工作空间登录后仅保存会话、等待用户选择，密码不落盘', async () => {
    const propagate = vi.spyOn(Storage.prototype, 'setItem')
    const auth = await login()
    expect(auth.displayName).toBe('jade')
    expect(auth.user).toEqual(workspaceUser)
    expect(auth.workspaces).toEqual(multipleWorkspaces)
    expect(auth.tenantWorkspaces).toEqual(multipleWorkspaces)
    expect(auth.isPlatformAdmin).toBe(false)
    expect(auth.defaultWorkspaceId).toBe('tenant:1001')
    expect(auth.selectedWorkspaceId).toBe(null)
    expect(auth.currentWorkspace).toBe(null)
    expect(auth.needsWorkspaceSelection).toBe(true)
    expect(propagate).toHaveBeenCalledTimes(1)
    expect(await auth.getAccessToken()).toBe('test-access')
    const saved = sessionStorage.getItem(AUTH_SESSION_KEY)!
    expect(saved).not.toContain(credentials.password)
    expect(saved).not.toContain('password')
    expect(localStorage.length).toBe(0)
    setActivePinia(createPinia())
    const restored = useAuthStore()
    expect(restored.hasSession).toBe(true)
    expect(restored.user).toEqual(workspaceUser)
    expect(restored.workspaces).toHaveLength(2)
    expect(restored.selectedWorkspaceId).toBe(null)
    expect(restored.needsWorkspaceSelection).toBe(true)
    expect(await restored.getAccessToken()).toBe('test-access')
    restored.logout()
    expect(restored.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it('仅有一个平台工作空间时登录后直接选中，不调用租户切换接口', async () => {
    const switched = vi.spyOn(api, 'switchTenant')
    const auth = await login(responseWith([platformWorkspace]))
    expect(switched).not.toHaveBeenCalled()
    expect(auth.selectedWorkspaceId).toBe('platform')
    expect(auth.currentWorkspace).toEqual(platformWorkspace)
    expect(auth.isPlatformAdmin).toBe(true)
    expect(auth.needsWorkspaceSelection).toBe(false)
    const saved = JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!)
    expect(saved.selectedWorkspaceId).toBe('platform')
  })

  it('仅有一个租户工作空间时自动切换租户并原子替换令牌', async () => {
    const switched = responseWith([firstTenant], {
      access_token: 'tenant-access',
      refresh_token: 'tenant-refresh',
    })
    vi.spyOn(api, 'switchTenant').mockResolvedValue(switched)
    const auth = await login(responseWith([firstTenant]))
    expect(api.switchTenant).toHaveBeenCalledExactlyOnceWith('1001', expect.any(AbortSignal))
    expect(auth.selectedWorkspaceId).toBe('tenant:1001')
    expect(auth.currentWorkspace).toEqual(firstTenant)
    expect(auth.needsWorkspaceSelection).toBe(false)
    expect(await auth.getAccessToken()).toBe('tenant-access')
    const saved = JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!)
    expect(saved.selectedWorkspaceId).toBe('tenant:1001')
    expect(saved.refreshToken).toBe('tenant-refresh')
  })

  it('单工作空间自动切换失败时清除会话并抛出错误', async () => {
    const error = Object.assign(new Error('租户不可用'), { status: 403 })
    vi.spyOn(api, 'switchTenant').mockRejectedValue(error)
    const auth = useAuthStore()
    vi.spyOn(api, 'submitLogin').mockResolvedValue(responseWith([firstTenant]))
    await expect(auth.login(credentials, new AbortController().signal)).rejects.toBe(error)
    expect(auth.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it('单工作空间自动切换响应缺少目标工作空间时清除会话并抛出错误', async () => {
    vi.spyOn(api, 'switchTenant').mockResolvedValue(responseWith([secondTenant]))
    const auth = useAuthStore()
    vi.spyOn(api, 'submitLogin').mockResolvedValue(responseWith([firstTenant]))
    await expect(auth.login(credentials, new AbortController().signal)).rejects.toThrow(
      '目标工作空间已不可用',
    )
    expect(auth.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it('单工作空间自动切换期间取消登录时不保留半成品会话', async () => {
    const switched = responseWith([firstTenant], { access_token: 'tenant-access' })
    const pending = defer<LoginResponse>()
    vi.spyOn(api, 'switchTenant').mockReturnValue(pending.promise)
    vi.spyOn(api, 'submitLogin').mockResolvedValue(responseWith([firstTenant]))
    const auth = useAuthStore()
    const controller = new AbortController()
    const loginTask = auth.login(credentials, controller.signal)
    await vi.waitFor(() => expect(api.switchTenant).toHaveBeenCalled())
    controller.abort()
    pending.resolve(switched)
    await expect(loginTask).resolves.toBe(false)
    expect(auth.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it.each([
    'invalid JSON',
    '{}',
    JSON.stringify({ username: 'jade', refreshExpiresAt: 1 }),
    JSON.stringify({
      username: 'jade',
      accessToken: 'test-access',
      refreshToken: 'test-refresh',
      accessExpiresAt: Date.now() + 3600000,
      refreshExpiresAt: Date.now() + 1296000000,
    }),
    JSON.stringify({
      authContext: { user_id: '9007199254740993', tenants: [] },
      accessToken: 'test-access',
      refreshToken: 'test-refresh',
      accessExpiresAt: Date.now() + 3600000,
      refreshExpiresAt: Date.now() + 1296000000,
    }),
  ])('损坏、旧模型或过期存储 %s 安全回退', (raw) => {
    sessionStorage.setItem(AUTH_SESSION_KEY, raw)
    expect(useAuthStore().hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it('存储中的选中工作空间必须属于工作空间列表', () => {
    sessionStorage.setItem(
      AUTH_SESSION_KEY,
      JSON.stringify({
        user: workspaceUser,
        workspaces: multipleWorkspaces,
        defaultWorkspaceId: 'tenant:1001',
        selectedWorkspaceId: 'tenant:9999',
        accessToken: 'test-access',
        refreshToken: 'test-refresh',
        accessExpiresAt: Date.now() + 3600000,
        refreshExpiresAt: Date.now() + 1296000000,
      }),
    )
    expect(useAuthStore().hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it('存储受限时当前内存会话仍可用', async () => {
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('blocked')
    })
    const auth = await login()
    expect(auth.hasSession).toBe(true)
    expect(await auth.getAccessToken()).toBe('test-access')
    auth.logout()
    expect(auth.hasSession).toBe(false)
  })

  it('新登录写入失败时移除旧会话，避免刷新后恢复上一个账号', async () => {
    const auth = await login(responseWith([platformWorkspace]))
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).not.toBe(null)
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('quota exceeded')
    })
    vi.spyOn(api, 'submitLogin').mockResolvedValue(
      responseWith([platformWorkspace], { user: { id: '9007199254740994', name: 'other' } }),
    )
    await auth.login({ ...credentials, username: 'other' }, new AbortController().signal)
    expect(auth.displayName).toBe('other')
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it('Access Token 将过期时合并并发刷新，保留原 Refresh Token、到期时间与工作空间选择', async () => {
    const auth = await login(responseWith([platformWorkspace]))
    const original = JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!)
    vi.advanceTimersByTime(86400 * 1000)
    const completion = defer<AccessTokens>()
    const refresh = vi.spyOn(api, 'refreshAccessToken').mockReturnValue(completion.promise)
    const first = auth.getAccessToken()
    const second = auth.getAccessToken()
    expect(refresh).toHaveBeenCalledExactlyOnceWith('test-refresh')
    completion.resolve({ token_type: 'Bearer', access_token: 'new-access', expires_in: 86400 })
    expect(await Promise.all([first, second])).toEqual(['new-access', 'new-access'])
    const updated = JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!)
    expect(updated.refreshToken).toBe(original.refreshToken)
    expect(updated.refreshExpiresAt).toBe(original.refreshExpiresAt)
    expect(updated.accessExpiresAt).toBeGreaterThan(original.accessExpiresAt)
    expect(updated.user).toEqual(workspaceUser)
    expect(updated.workspaces).toEqual([platformWorkspace])
    expect(updated.selectedWorkspaceId).toBe('platform')
  })

  it('Refresh Token 过期后清除会话', async () => {
    const auth = await login()
    vi.advanceTimersByTime(1296000 * 1000)
    expect(await auth.getAccessToken()).toBe(null)
    expect(auth.hasSession).toBe(false)
  })

  it('新 Token 再次刷新期间，迟到的旧 Token 恢复也等待当前刷新', async () => {
    const auth = await login()
    const refresh = vi.spyOn(api, 'refreshAccessToken').mockResolvedValue({
      token_type: 'Bearer',
      access_token: 'new-access',
      expires_in: 86400,
    })
    expect(await auth.refreshSession('test-access')).toBe('new-access')
    const completion = defer<AccessTokens>()
    refresh.mockReturnValue(completion.promise)
    const current = auth.refreshSession('new-access')
    const late = auth.refreshSession('test-access')
    completion.resolve({ token_type: 'Bearer', access_token: 'latest-access', expires_in: 86400 })
    expect(await Promise.all([current, late])).toEqual(['latest-access', 'latest-access'])
    expect(refresh).toHaveBeenCalledTimes(2)
  })

  it.each([401, 503])('刷新 HTTP %s 失败后清除会话', async (status) => {
    const auth = await login()
    vi.advanceTimersByTime(86400 * 1000)
    const error = Object.assign(new Error('refresh failed'), { status })
    vi.spyOn(api, 'refreshAccessToken').mockRejectedValueOnce(error)
    await expect(auth.getAccessToken()).rejects.toBe(error)
    expect(auth.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it('退出后迟到的刷新不能恢复会话', async () => {
    const auth = await login()
    vi.advanceTimersByTime(86400 * 1000)
    const completion = defer<AccessTokens>()
    vi.spyOn(api, 'refreshAccessToken').mockReturnValue(completion.promise)
    const pending = auth.getAccessToken()
    auth.logout()
    completion.resolve({ token_type: 'Bearer', access_token: 'stale-access', expires_in: 86400 })
    expect(await pending).toBe(null)
    expect(auth.hasSession).toBe(false)
  })

  it('切换账号后旧刷新不能覆盖新登录', async () => {
    const auth = await login()
    vi.advanceTimersByTime(86400 * 1000)
    const completion = defer<AccessTokens>()
    vi.spyOn(api, 'refreshAccessToken').mockReturnValue(completion.promise)
    const pending = auth.getAccessToken()
    vi.spyOn(api, 'submitLogin').mockResolvedValue(
      responseWith(multipleWorkspaces, { user: { id: '9007199254740994', name: 'other' } }),
    )
    await auth.login({ ...credentials, username: 'other' }, new AbortController().signal)
    completion.resolve({ token_type: 'Bearer', access_token: 'stale-access', expires_in: 86400 })
    expect(await pending).toBe(null)
    expect(auth.displayName).toBe('other')
    expect(await auth.getAccessToken()).toBe('test-access')
  })
})

describe('工作空间选择与切换', () => {
  it('选择平台工作空间只更新本地选择，不发送租户切换请求', async () => {
    const switched = vi.spyOn(api, 'switchTenant')
    const auth = await login(responseWith([platformWorkspace, ...multipleWorkspaces]))
    expect(auth.selectedWorkspaceId).toBe(null)
    const version = auth.getSessionVersion()
    await expect(auth.switchWorkspace('platform')).resolves.toBe(true)
    expect(switched).not.toHaveBeenCalled()
    expect(auth.selectedWorkspaceId).toBe('platform')
    expect(auth.currentWorkspace).toEqual(platformWorkspace)
    expect(auth.needsWorkspaceSelection).toBe(false)
    expect(auth.getSessionVersion()).toBe(version + 1)
    expect(await auth.getAccessToken()).toBe('test-access')
    const saved = JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!)
    expect(saved.selectedWorkspaceId).toBe('platform')
  })

  it('选择租户工作空间调用 switch-tenant 并原子替换令牌与 Workspace 模型', async () => {
    const auth = await login(responseWith([platformWorkspace, ...multipleWorkspaces]))
    const switchedResponse = responseWith([platformWorkspace, ...multipleWorkspaces], {
      access_token: 'tenant-access',
      refresh_token: 'tenant-refresh',
      defaultWorkspaceId: 'tenant:2001',
    })
    vi.spyOn(api, 'switchTenant').mockResolvedValue(switchedResponse)
    const version = auth.getSessionVersion()
    await expect(auth.switchWorkspace('tenant:2001')).resolves.toBe(true)
    expect(api.switchTenant).toHaveBeenCalledExactlyOnceWith('2001', undefined)
    expect(auth.displayName).toBe('jade')
    expect(auth.selectedWorkspaceId).toBe('tenant:2001')
    expect(auth.currentWorkspace).toEqual(secondTenant)
    expect(auth.defaultWorkspaceId).toBe('tenant:2001')
    expect(await auth.getAccessToken()).toBe('tenant-access')
    expect(auth.getSessionVersion()).toBe(version + 1)
    const saved = JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!)
    expect(saved.refreshToken).toBe('tenant-refresh')
    expect(saved.selectedWorkspaceId).toBe('tenant:2001')
    expect(saved.defaultWorkspaceId).toBe('tenant:2001')
    expect(saved.workspaces).toEqual([platformWorkspace, ...multipleWorkspaces])
  })

  it('切换工作空间失败时保留原令牌、模型与当前选择', async () => {
    const auth = await login(responseWith([platformWorkspace, ...multipleWorkspaces]))
    await auth.switchWorkspace('platform')
    const error = Object.assign(new Error('无法切换'), { status: 403 })
    vi.spyOn(api, 'switchTenant').mockRejectedValue(error)
    await expect(auth.switchWorkspace('tenant:2001')).rejects.toBe(error)
    expect(auth.hasSession).toBe(true)
    expect(auth.selectedWorkspaceId).toBe('platform')
    expect(auth.currentWorkspace).toEqual(platformWorkspace)
    expect(await auth.getAccessToken()).toBe('test-access')
  })

  it('不存在的目标工作空间不发送请求并返回 false', async () => {
    const switched = vi.spyOn(api, 'switchTenant')
    const auth = await login()
    await expect(auth.switchWorkspace('tenant:9999')).resolves.toBe(false)
    expect(switched).not.toHaveBeenCalled()
    expect(auth.selectedWorkspaceId).toBe(null)
  })

  it('切换工作空间期间迟到的旧刷新结果被丢弃', async () => {
    const auth = await login(responseWith([platformWorkspace, ...multipleWorkspaces]))
    await auth.switchWorkspace('platform')
    vi.advanceTimersByTime(86400 * 1000)
    const refresh = defer<AccessTokens>()
    vi.spyOn(api, 'refreshAccessToken').mockReturnValue(refresh.promise)
    const pending = auth.getAccessToken()
    vi.spyOn(api, 'switchTenant').mockResolvedValue(
      responseWith([platformWorkspace, ...multipleWorkspaces], {
        access_token: 'tenant-access',
        refresh_token: 'tenant-refresh',
        defaultWorkspaceId: 'tenant:2001',
      }),
    )
    await auth.switchWorkspace('tenant:2001')
    refresh.resolve({ token_type: 'Bearer', access_token: 'stale-access', expires_in: 86400 })
    expect(await pending).toBe(null)
    expect(await auth.getAccessToken()).toBe('tenant-access')
    expect(auth.selectedWorkspaceId).toBe('tenant:2001')
  })
})

describe('工作空间权限码', () => {
  it('响应未下发权限码时权限集合保持空缺', async () => {
    const auth = await login(responseWith([platformWorkspace]))
    expect(auth.permissions).toBe(null)
    const saved = JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!)
    expect(saved.permissions).toEqual({})
  })

  it('登录响应下发的权限码归属平台工作空间，选择平台后生效', async () => {
    const auth = await login(
      responseWith([platformWorkspace, ...multipleWorkspaces], {
        permissions: ['platform:tenant:read', 'platform:user:read'],
      }),
    )
    expect(auth.permissions).toBe(null)
    await auth.switchWorkspace('platform')
    expect(auth.permissions).toEqual(new Set(['platform:tenant:read', 'platform:user:read']))
  })

  it('切换租户后使用租户响应的权限码，切回平台恢复登录时的平台权限码', async () => {
    const auth = await login(
      responseWith([platformWorkspace, ...multipleWorkspaces], {
        permissions: ['platform:tenant:read'],
      }),
    )
    await auth.switchWorkspace('platform')
    vi.spyOn(api, 'switchTenant').mockResolvedValue(
      responseWith([platformWorkspace, ...multipleWorkspaces], {
        permissions: ['iam:member:read'],
      }),
    )
    await auth.switchWorkspace('tenant:2001')
    expect(auth.permissions).toEqual(new Set(['iam:member:read']))
    const saved = JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!)
    expect(saved.permissions).toEqual({
      platform: ['platform:tenant:read'],
      'tenant:2001': ['iam:member:read'],
    })
    await auth.switchWorkspace('platform')
    expect(auth.permissions).toEqual(new Set(['platform:tenant:read']))
  })

  it('切换租户响应未携带权限码时清除该租户旧缓存并保留平台权限码', async () => {
    const auth = await login(
      responseWith([platformWorkspace, ...multipleWorkspaces], {
        permissions: ['platform:tenant:read'],
      }),
    )
    await auth.switchWorkspace('platform')
    const switched = vi.spyOn(api, 'switchTenant')
    switched.mockResolvedValueOnce(
      responseWith([platformWorkspace, ...multipleWorkspaces], {
        permissions: ['iam:member:read'],
      }),
    )
    await auth.switchWorkspace('tenant:2001')
    expect(auth.permissions).toEqual(new Set(['iam:member:read']))
    switched.mockResolvedValueOnce(responseWith([platformWorkspace, ...multipleWorkspaces]))
    await auth.switchWorkspace('tenant:1001')
    expect(auth.permissions).toBe(null)
    switched.mockResolvedValueOnce(responseWith([platformWorkspace, ...multipleWorkspaces]))
    await auth.switchWorkspace('tenant:2001')
    expect(auth.permissions).toBe(null)
    await auth.switchWorkspace('platform')
    expect(auth.permissions).toEqual(new Set(['platform:tenant:read']))
  })

  it('切换租户响应移除的工作空间不再保留权限码缓存', async () => {
    const auth = await login(
      responseWith([platformWorkspace, ...multipleWorkspaces], {
        permissions: ['platform:user:read'],
      }),
    )
    vi.spyOn(api, 'switchTenant').mockResolvedValue(
      responseWith([secondTenant], { permissions: ['iam:member:read'] }),
    )
    await auth.switchWorkspace('tenant:2001')
    const saved = JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!)
    expect(saved.permissions).toEqual({ 'tenant:2001': ['iam:member:read'] })
    setActivePinia(createPinia())
    const restored = useAuthStore()
    expect(restored.hasSession).toBe(true)
    expect(restored.permissions).toEqual(new Set(['iam:member:read']))
  })

  it('会话恢复保留各工作空间权限码，工作空间归属必须在列表中', async () => {
    const auth = await login(
      responseWith([platformWorkspace], { permissions: ['platform:user:read'] }),
    )
    expect(auth.permissions).toEqual(new Set(['platform:user:read']))
    setActivePinia(createPinia())
    const restored = useAuthStore()
    expect(restored.permissions).toEqual(new Set(['platform:user:read']))

    sessionStorage.setItem(
      AUTH_SESSION_KEY,
      JSON.stringify({
        ...JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!),
        permissions: { 'tenant:9999': ['platform:user:read'] },
      }),
    )
    setActivePinia(createPinia())
    const invalid = useAuthStore()
    expect(invalid.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it.each([
    { platform: 'platform:user:read' },
    { platform: ['platform:user:read', ''] },
    { platform: [' platform:user:read'] },
    { platform: [1] },
    ['platform:user:read'],
  ])('拒绝非法权限缓存 %j 并清除会话', (permissions) => {
    sessionStorage.setItem(
      AUTH_SESSION_KEY,
      JSON.stringify({
        user: workspaceUser,
        workspaces: [platformWorkspace],
        defaultWorkspaceId: 'platform',
        selectedWorkspaceId: 'platform',
        accessToken: 'test-access',
        refreshToken: 'test-refresh',
        accessExpiresAt: Date.now() + 3600000,
        refreshExpiresAt: Date.now() + 1296000000,
        permissions,
      }),
    )
    const invalid = useAuthStore()
    expect(invalid.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })
})
