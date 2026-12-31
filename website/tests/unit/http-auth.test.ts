import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import axios, { AxiosError, AxiosHeaders } from 'axios'
import type { AxiosAdapter, AxiosResponse, InternalAxiosRequestConfig } from 'axios'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { configureAuthInterceptors } from '@/app/configure-http-auth'
import { httpClient } from '@/api/client'
import { AUTH_SESSION_KEY, useAuthStore } from '@/stores/auth'

const originalAdapter = httpClient.defaults.adapter
const user = { id: '9007199254740993', name: 'jade' }
const workspaces = [{ id: 'platform', scope: 'PLATFORM', name: '平台管理中心' }]
const workspaceContext = { user, workspaces, defaultWorkspaceId: 'platform' }
let auth: ReturnType<typeof useAuthStore>
let router: ReturnType<typeof createRouter>
let unbind: (() => void) | undefined
const refreshData = { token_type: 'Bearer', access_token: 'new-access', expires_in: 86400 }
const defer = () => {
  let resolve!: () => void
  const promise = new Promise<void>((done) => {
    resolve = done
  })
  return { promise, resolve }
}
const pathOf = (config: InternalAxiosRequestConfig) =>
  new URL(config.url!, window.location.origin).pathname.replace(/\/+$/, '')
const success = (config: InternalAxiosRequestConfig, data: unknown): AxiosResponse => ({
  config,
  status: 200,
  statusText: 'OK',
  headers: new AxiosHeaders(),
  data: JSON.stringify({ code: 200, message: 'success', data, request_id: 'test-request' }),
})
const fail = (
  config: InternalAxiosRequestConfig,
  status = 401,
  code = 'AUTH.AUTHENTICATION_REQUIRED',
): never => {
  throw new AxiosError('HTTP error', AxiosError.ERR_BAD_RESPONSE, config, undefined, {
    config,
    status,
    statusText: String(status),
    headers: new AxiosHeaders(),
    data: JSON.stringify({ code, message: 'error', data: null, request_id: 'test-request' }),
  })
}
const useAdapter = (
  handler: (config: InternalAxiosRequestConfig) => AxiosResponse | Promise<AxiosResponse>,
) => {
  const adapter: AxiosAdapter = async (config) => handler(config)
  const spy = vi.fn(adapter)
  httpClient.defaults.adapter = spy
  return spy
}

beforeEach(async () => {
  sessionStorage.clear()
  sessionStorage.setItem(
    AUTH_SESSION_KEY,
    JSON.stringify({
      ...workspaceContext,
      selectedWorkspaceId: 'platform',
      accessToken: 'old-access',
      refreshToken: 'test-refresh',
      accessExpiresAt: Date.now() + 3600000,
      refreshExpiresAt: Date.now() + 1296000000,
    }),
  )
  setActivePinia(createPinia())
  auth = useAuthStore()
  router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/workspace', component: {} },
      { path: '/login', component: {} },
    ],
  })
  await router.push('/workspace')
  unbind = configureAuthInterceptors(auth, router)
})
afterEach(() => {
  unbind?.()
  httpClient.defaults.adapter = originalAdapter
})

describe('自动 Bearer Token 与 401 恢复', () => {
  it('正常业务请求自动携带 Access Token', async () => {
    const adapter = useAdapter((config) => success(config, ['record']))
    const response = await httpClient.get('/api/v1/users')
    expect(response.data).toEqual(['record'])
    expect(adapter.mock.calls[0]![0].headers.get('Authorization')).toBe('Bearer old-access')
  })

  it('401 强制刷新尚未到本地过期时间的 Token，并以原请求重试一次', async () => {
    const businessCalls: unknown[] = []
    let refreshes = 0
    useAdapter((config) => {
      if (pathOf(config) === '/api/v1/auth/refresh') {
        refreshes += 1
        expect(config.headers.has('Authorization')).toBe(false)
        expect(JSON.parse(config.data)).toEqual({ refresh_token: 'test-refresh' })
        return success(config, refreshData)
      }
      businessCalls.push({
        method: config.method,
        url: config.url,
        params: config.params,
        body: config.data,
        authorization: config.headers.get('Authorization'),
        customHeader: config.headers.get('X-Test'),
      })
      if (businessCalls.length === 1) return fail(config)
      return success(config, { saved: true })
    })
    const response = await httpClient.post(
      '/api/v1/test-resource',
      { id: '9223372036854775807' },
      { params: { q: 'test' }, headers: { 'X-Test': 'preserved' } },
    )
    expect(response.data).toEqual({ saved: true })
    expect(refreshes).toBe(1)
    const expected = {
      method: 'post',
      url: '/api/v1/test-resource',
      params: { q: 'test' },
      body: JSON.stringify({ id: '9223372036854775807' }),
      customHeader: 'preserved',
    }
    expect(businessCalls).toEqual([
      { ...expected, authorization: 'Bearer old-access' },
      { ...expected, authorization: 'Bearer new-access' },
    ])
    expect(JSON.parse(sessionStorage.getItem(AUTH_SESSION_KEY)!).refreshToken).toBe('test-refresh')
  })

  it('多个并发 401 只刷新一次，每个业务请求各自重试', async () => {
    const gate = defer()
    let refreshes = 0
    const attempts: Record<string, number> = {}
    useAdapter(async (config) => {
      if (pathOf(config) === '/api/v1/auth/refresh') {
        refreshes += 1
        await gate.promise
        return success(config, refreshData)
      }
      const url = config.url!
      attempts[url] = (attempts[url] ?? 0) + 1
      if (config.headers.get('Authorization') === 'Bearer old-access') return fail(config)
      return success(config, url)
    })
    const requests = Promise.all([
      httpClient.get('/api/v1/first'),
      httpClient.get('/api/v1/second'),
    ])
    await vi.waitFor(() => expect(refreshes).toBe(1))
    gate.resolve()
    expect((await requests).map((response) => response.data)).toEqual([
      '/api/v1/first',
      '/api/v1/second',
    ])
    expect(refreshes).toBe(1)
    expect(attempts).toEqual({ '/api/v1/first': 2, '/api/v1/second': 2 })
  })

  it('刷新完成后才到达的旧 Token 401 复用新令牌，不重复刷新', async () => {
    const late = defer()
    let refreshes = 0
    useAdapter(async (config) => {
      if (pathOf(config) === '/api/v1/auth/refresh') {
        refreshes += 1
        return success(config, refreshData)
      }
      if (config.headers.get('Authorization') === 'Bearer old-access') {
        if (config.url === '/api/v1/late') await late.promise
        return fail(config)
      }
      return success(config, true)
    })
    const slow = httpClient.get('/api/v1/late')
    await httpClient.get('/api/v1/first')
    late.resolve()
    expect((await slow).data).toBe(true)
    expect(refreshes).toBe(1)
  })

  it.each(['401', '503', 'network', 'timeout', 'invalid-response'])(
    '刷新失败（%s）清除会话并跳转登录页',
    async (failure) => {
      let refreshes = 0
      const redirect = vi.spyOn(router, 'replace')
      useAdapter((config) => {
        if (pathOf(config) !== '/api/v1/auth/refresh') return fail(config)
        refreshes += 1
        if (failure === 'network')
          throw new AxiosError('Network Error', AxiosError.ERR_NETWORK, config)
        if (failure === 'timeout') throw new AxiosError('timeout', AxiosError.ETIMEDOUT, config)
        if (failure === 'invalid-response') return success(config, {})
        return fail(
          config,
          Number(failure),
          failure === '401' ? 'AUTH.INVALID_REFRESH_TOKEN' : 'COMMON.UNAVAILABLE',
        )
      })
      await expect(httpClient.get('/api/v1/users')).rejects.toBeInstanceOf(Error)
      expect(refreshes).toBe(1)
      expect(auth.hasSession).toBe(false)
      expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
      expect(router.currentRoute.value.path).toBe('/login')
      expect(redirect).toHaveBeenCalledExactlyOnceWith({
        path: '/login',
        query: { redirect: '/workspace' },
        replace: true,
      })
    },
  )

  it('并发刷新失败只清理和跳转一次，所有等待请求均结束', async () => {
    const gate = defer()
    let refreshes = 0
    const redirect = vi.spyOn(router, 'replace')
    const logout = vi.spyOn(auth, 'logout')
    useAdapter(async (config) => {
      if (pathOf(config) === '/api/v1/auth/refresh') {
        refreshes += 1
        await gate.promise
        return fail(config, 401, 'AUTH.INVALID_REFRESH_TOKEN')
      }
      return fail(config)
    })
    const pending = Promise.allSettled([
      httpClient.get('/api/v1/first'),
      httpClient.get('/api/v1/second'),
    ])
    await vi.waitFor(() => expect(refreshes).toBe(1))
    gate.resolve()
    expect((await pending).map((result) => result.status)).toEqual(['rejected', 'rejected'])
    expect(redirect).toHaveBeenCalledTimes(1)
    expect(logout).toHaveBeenCalledTimes(1)
    expect(router.currentRoute.value.path).toBe('/login')
  })

  it('重试后仍 401 时停止重试并退出，不形成刷新循环', async () => {
    let refreshes = 0
    let attempts = 0
    useAdapter((config) => {
      if (pathOf(config) === '/api/v1/auth/refresh') {
        refreshes += 1
        return success(config, refreshData)
      }
      attempts += 1
      return fail(config)
    })
    await expect(httpClient.get('/api/v1/users')).rejects.toMatchObject({ status: 401 })
    expect(refreshes).toBe(1)
    expect(attempts).toBe(2)
    expect(auth.hasSession).toBe(false)
    expect(router.currentRoute.value.path).toBe('/login')
  })

  it('403 不刷新或退出，保留后端权限拒绝', async () => {
    const adapter = useAdapter((config) => fail(config, 403, 'AUTH.PERMISSION_DENIED'))
    await expect(httpClient.get('/api/v1/users')).rejects.toMatchObject({ status: 403 })
    expect(adapter).toHaveBeenCalledTimes(1)
    expect(auth.hasSession).toBe(true)
    expect(router.currentRoute.value.path).toBe('/workspace')
  })

  it.each([
    '/api/v1/auth/login',
    '/api/v1/auth/login?source=test',
    '/api/v1/auth/refresh/',
    `${window.location.origin}/api/v1/auth/refresh`,
  ])('登录／刷新 %s 不附带令牌，不自动重试或跳转', async (url) => {
    const adapter = useAdapter((config) => fail(config))
    await expect(httpClient.post(url, {})).rejects.toMatchObject({ status: 401 })
    expect(adapter).toHaveBeenCalledTimes(1)
    expect(adapter.mock.calls[0]![0].headers.has('Authorization')).toBe(false)
    expect(auth.hasSession).toBe(true)
    expect(router.currentRoute.value.path).toBe('/workspace')
  })

  it('绝对地址的第三方请求不自动发送 Token 或触发刷新', async () => {
    const adapter = useAdapter((config) => fail(config))
    await expect(httpClient.get('https://thirdparty.invalid/data')).rejects.toMatchObject({
      status: 401,
    })
    expect(adapter).toHaveBeenCalledTimes(1)
    expect(adapter.mock.calls[0]![0].headers.has('Authorization')).toBe(false)
    expect(auth.hasSession).toBe(true)
  })

  it('代理路径前缀下的登录接口同样排除自动鉴权和重试', async () => {
    const adapter = useAdapter((config) => fail(config))
    await expect(
      httpClient.post('/api/v1/auth/login', {}, { baseURL: '/gateway' }),
    ).rejects.toMatchObject({ status: 401 })
    expect(adapter).toHaveBeenCalledTimes(1)
    expect(adapter.mock.calls[0]![0].headers.has('Authorization')).toBe(false)
    expect(auth.hasSession).toBe(true)
  })

  it('Access Token 即将过期时先刷新，再发送业务请求', async () => {
    vi.spyOn(Date, 'now').mockReturnValue(Date.now() + 3600000)
    const urls: string[] = []
    useAdapter((config) => {
      urls.push(config.url!)
      if (pathOf(config) === '/api/v1/auth/refresh') return success(config, refreshData)
      expect(config.headers.get('Authorization')).toBe('Bearer new-access')
      return success(config, true)
    })
    expect((await httpClient.get('/api/v1/users')).data).toBe(true)
    expect(urls).toEqual(['/api/v1/auth/refresh', '/api/v1/users'])
  })

  it('请求前的主动刷新失败同样清除会话并跳转', async () => {
    vi.spyOn(Date, 'now').mockReturnValue(Date.now() + 3600000)
    const adapter = useAdapter((config) => fail(config, 503, 'COMMON.UNAVAILABLE'))
    await expect(httpClient.get('/api/v1/users')).rejects.toMatchObject({ status: 503 })
    expect(adapter).toHaveBeenCalledTimes(1)
    expect(auth.hasSession).toBe(false)
    expect(router.currentRoute.value.path).toBe('/login')
  })

  it('没有可用会话时直接跳转，不发送无令牌业务请求', async () => {
    auth.logout()
    const adapter = useAdapter((config) => success(config, true))
    await expect(httpClient.get('/api/v1/users')).rejects.toSatisfy(axios.isCancel)
    expect(adapter).not.toHaveBeenCalled()
    expect(router.currentRoute.value.path).toBe('/login')
  })

  it('等待刷新期间取消的请求不再重试，其他请求仍可恢复', async () => {
    const gate = defer()
    const controller = new AbortController()
    let refreshes = 0
    const attempts: Record<string, number> = {}
    useAdapter(async (config) => {
      if (pathOf(config) === '/api/v1/auth/refresh') {
        refreshes += 1
        await gate.promise
        return success(config, refreshData)
      }
      attempts[config.url!] = (attempts[config.url!] ?? 0) + 1
      if (config.headers.get('Authorization') === 'Bearer old-access') return fail(config)
      return success(config, true)
    })
    const canceled = httpClient.get('/api/v1/canceled', { signal: controller.signal })
    const canceledCheck = expect(canceled).rejects.toSatisfy(axios.isCancel)
    const active = httpClient.get('/api/v1/active')
    await vi.waitFor(() => expect(refreshes).toBe(1))
    controller.abort()
    gate.resolve()
    await canceledCheck
    expect((await active).data).toBe(true)
    expect(attempts).toEqual({ '/api/v1/canceled': 1, '/api/v1/active': 2 })
    expect(auth.hasSession).toBe(true)
  })

  it.each([true, false])(
    '刷新期间切换账号后旧结果（成功：%s）不重试或清除新会话',
    async (succeeds) => {
      const gate = defer()
      let refreshes = 0
      let attempts = 0
      useAdapter(async (config) => {
        if (pathOf(config) === '/api/v1/auth/login')
          return success(config, {
            ...refreshData,
            access_token: 'other-access',
            refresh_token: 'other-refresh',
            refresh_expires_in: 1296000,
            ...workspaceContext,
            user: { ...user, name: 'other' },
          })
        if (pathOf(config) === '/api/v1/auth/refresh') {
          refreshes += 1
          await gate.promise
          return succeeds ? success(config, refreshData) : fail(config)
        }
        attempts += 1
        return fail(config)
      })
      const pending = httpClient.get('/api/v1/users')
      const assertion = expect(pending).rejects.toSatisfy(axios.isCancel)
      await vi.waitFor(() => expect(refreshes).toBe(1))
      await auth.login({ username: 'other', password: 'local-test' }, new AbortController().signal)
      gate.resolve()
      await assertion
      expect(attempts).toBe(1)
      expect(auth.displayName).toBe('other')
      expect(await auth.getAccessToken()).toBe('other-access')
      expect(router.currentRoute.value.path).toBe('/workspace')
    },
  )

  it('刷新期间退出后迟到的成功结果不恢复会话或重试', async () => {
    const gate = defer()
    let refreshes = 0
    let attempts = 0
    useAdapter(async (config) => {
      if (pathOf(config) === '/api/v1/auth/refresh') {
        refreshes += 1
        await gate.promise
        return success(config, refreshData)
      }
      attempts += 1
      return fail(config)
    })
    const pending = httpClient.get('/api/v1/users')
    const assertion = expect(pending).rejects.toSatisfy(axios.isCancel)
    await vi.waitFor(() => expect(refreshes).toBe(1))
    auth.logout()
    gate.resolve()
    await assertion
    expect(attempts).toBe(1)
    expect(auth.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })
})
