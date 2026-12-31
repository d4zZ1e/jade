import { afterEach, describe, expect, it, vi } from 'vitest'
import axios, { AxiosError, AxiosHeaders, CanceledError } from 'axios'
import type { AxiosAdapter, AxiosResponse, InternalAxiosRequestConfig } from 'axios'
import { refreshAccessToken, submitLogin } from '@/api/auth'
import { httpClient } from '@/api/client'
import { isTenantId } from '@/types/login'

const tokens = {
  token_type: 'Bearer',
  access_token: 'test-access',
  expires_in: 86400,
  refresh_token: 'test-refresh',
  refresh_expires_in: 1296000,
}
const originalAdapter = httpClient.defaults.adapter
const mockAdapter = (implementation: AxiosAdapter) => {
  const adapter = vi.fn(implementation)
  httpClient.defaults.adapter = adapter
  return adapter
}
const respond = (data: unknown, status = 200, headers: Record<string, string> = {}) =>
  mockAdapter(async (config) => {
    const response: AxiosResponse<unknown> = {
      data: JSON.stringify(data),
      status,
      statusText: String(status),
      headers: new AxiosHeaders(headers),
      config,
    }
    if (status >= 400) {
      throw new AxiosError('HTTP error', AxiosError.ERR_BAD_RESPONSE, config, undefined, response)
    }
    return response
  })
const success = (data: unknown = tokens) => ({
  code: 200,
  message: 'success',
  data,
  request_id: 'test-request',
})
const credentials = {
  tenant: ' 9223372036854775807 ',
  username: ' Alice ',
  password: '  test value  ',
}
afterEach(() => {
  httpClient.defaults.adapter = originalAdapter
})

describe('IAM 登录接口与 Axios 拦截器', () => {
  it('请求拦截器统一 JSON、语言、超时和凭据配置，保留租户与密码精度', async () => {
    const adapter = respond(success())
    const controller = new AbortController()
    await expect(submitLogin(credentials, controller.signal)).resolves.toEqual(tokens)
    const [config] = adapter.mock.calls[0]!
    expect(config.url).toBe('/api/v1/auth/login')
    expect(config.method).toBe('post')
    expect(config.baseURL).toBe('')
    expect(config.timeout).toBe(15000)
    expect(config.withCredentials).toBe(false)
    expect(config.fetchOptions).toEqual({ cache: 'no-store' })
    expect(config.signal).toBe(controller.signal)
    expect(config.headers.get('Content-Type')).toBe('application/json')
    expect(config.headers.get('Accept')).toBe('application/json')
    expect(config.headers.get('Accept-Language')).toBe('zh-CN')
    expect(JSON.parse(config.data)).toEqual({
      username: 'Alice',
      password: '  test value  ',
      tenant_id: '9223372036854775807',
    })
    expect(config.headers.has('Authorization')).toBe(false)
    expect(config.headers.has('X-Tenant-ID')).toBe(false)
  })

  it('响应拦截器解包业务数据，保留 Axios HTTP 元信息', async () => {
    respond(success())
    const response = await httpClient.post('/api/v1/auth/login', {})
    expect(response.status).toBe(200)
    expect(response.data).toEqual(tokens)
    expect(response.data).not.toHaveProperty('request_id')
  })

  it('留空租户时完全省略 tenant_id', async () => {
    const adapter = respond(success())
    await submitLogin({ ...credentials, tenant: '  ' }, new AbortController().signal)
    expect(JSON.parse(adapter.mock.calls[0]![0].data)).not.toHaveProperty('tenant_id')
  })

  it.each([
    [401, 'AUTH.INVALID_CREDENTIALS', '用户名、密码或租户信息不正确'],
    [429, 'COMMON.RATE_LIMITED', '登录尝试过于频繁'],
    [503, 'COMMON.UNAVAILABLE', '认证服务暂不可用'],
    [500, 'COMMON.INTERNAL', '认证服务暂不可用'],
    [400, 'COMMON.BAD_REQUEST', '登录信息格式不正确'],
  ])('HTTP %s 映射中文错误并保留追踪信息，不携带请求凭据', async (status, code, message) => {
    respond({ code, message: 'internal details', data: null, request_id: 'test-request' }, status, {
      'Retry-After': '30',
    })
    const error = await submitLogin(credentials, new AbortController().signal).catch(
      (value: unknown) => value,
    )
    expect(error).toMatchObject({
      message: expect.stringContaining(message),
      status,
      code,
      requestId: 'test-request',
      retryAfter: 30,
    })
    expect(error).not.toHaveProperty('config')
    expect(error).not.toHaveProperty('request')
    expect(error).not.toHaveProperty('response')
    expect(error).not.toHaveProperty('cause')
    expect(JSON.stringify(error)).not.toContain(credentials.password)
  })

  it('非 JSON 服务错误仍提供中文提示', async () => {
    respond('Bad Gateway', 502)
    await expect(submitLogin(credentials, new AbortController().signal)).rejects.toMatchObject({
      status: 502,
      message: '认证服务暂不可用，请稍后重试。',
    })
  })

  it.each([
    null,
    'not JSON',
    { code: 200, data: {} },
    { code: 200, message: 'success' },
    success({ ...tokens, expires_in: -1 }),
    success({ ...tokens, refresh_token: '' }),
  ])('拒绝不完整成功响应 %j', async (payload) => {
    respond(payload)
    await expect(submitLogin(credentials, new AbortController().signal)).rejects.toThrow(
      '响应格式异常',
    )
  })

  it('网络故障提供可重试的中文提示', async () => {
    mockAdapter(async (config) => {
      throw new AxiosError('Network Error', AxiosError.ERR_NETWORK, config)
    })
    await expect(submitLogin(credentials, new AbortController().signal)).rejects.toThrow(
      '无法连接认证服务',
    )
  })

  it.each([AxiosError.ECONNABORTED, AxiosError.ETIMEDOUT])(
    'Axios 超时 %s 提供中文提示',
    async (code) => {
      mockAdapter(async (config) => {
        throw new AxiosError('timeout', code, config)
      })
      await expect(submitLogin(credentials, new AbortController().signal)).rejects.toThrow(
        '登录请求超时',
      )
    },
  )

  it('保留主动取消语义，不将其转换为网络错误', async () => {
    const controller = new AbortController()
    const adapter = mockAdapter(
      (config: InternalAxiosRequestConfig) =>
        new Promise((_resolve, reject) => {
          config.signal!.addEventListener!(
            'abort',
            () => reject(new CanceledError('canceled', config)),
            { once: true },
          )
        }),
    )
    const pending = submitLogin(credentials, controller.signal)
    const assertion = expect(pending).rejects.toSatisfy(axios.isCancel)
    await vi.waitFor(() => expect(adapter).toHaveBeenCalledOnce())
    controller.abort()
    await assertion
  })

  it('请求前已取消时不进入适配器', async () => {
    const adapter = respond(success())
    const controller = new AbortController()
    controller.abort()
    await expect(submitLogin(credentials, controller.signal)).rejects.toSatisfy(axios.isCancel)
    expect(adapter).not.toHaveBeenCalled()
  })

  it('请求拦截器异常原样拒绝，不发送请求', async () => {
    const adapter = respond(success())
    const error = new Error('request configuration failed')
    const id = httpClient.interceptors.request.use(() => {
      throw error
    })
    try {
      await expect(submitLogin(credentials, new AbortController().signal)).rejects.toBe(error)
      expect(adapter).not.toHaveBeenCalled()
    } finally {
      httpClient.interceptors.request.eject(id)
    }
  })

  it('刷新仅提交 refresh_token 并接受不轮换的响应', async () => {
    const access = { token_type: 'Bearer', access_token: 'new-access', expires_in: 86400 }
    const adapter = respond(success(access))
    await expect(refreshAccessToken('test-refresh')).resolves.toEqual(access)
    expect(adapter.mock.calls[0]![0].url).toBe('/api/v1/auth/refresh')
    expect(JSON.parse(adapter.mock.calls[0]![0].data)).toEqual({ refresh_token: 'test-refresh' })
  })
})

describe('租户 ID 精度与格式', () => {
  it.each(['1', '9223372036854775807'])('接受合法 i64 %s', (value) =>
    expect(isTenantId(value)).toBe(true),
  )
  it.each(['0', '-1', '01', 'team', '1.2', '1e3', '9223372036854775808', '99999999999999999999'])(
    '拒绝非法 ID %s',
    (value) => expect(isTenantId(value)).toBe(false),
  )
})
