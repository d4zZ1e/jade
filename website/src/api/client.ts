import axios, { AxiosHeaders, CanceledError } from 'axios'
import type { AxiosResponse, InternalAxiosRequestConfig } from 'axios'
import { apiBaseUrl } from '@/config/env'
import { locale, t } from '@/i18n'

export interface ApiError extends Error {
  status: number
  code?: string
  requestId?: string
  retryAfter?: number
}

export interface ApiResponse<T> extends AxiosResponse<T> {
  pagination?: unknown
}

export const isInvalidResponseError = (error: unknown): error is Error =>
  error instanceof Error &&
  (error.message.includes('响应格式异常') ||
    (error.message.includes('Invalid ') && error.message.includes('service response')))

export const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

const errorMessageKeys = {
  'AUTH.INVALID_CREDENTIALS': 'api.auth.invalidCredentials',
  'AUTH.INVALID_REFRESH_TOKEN': 'api.auth.invalidRefreshToken',
  'AUTH.AUTHENTICATION_REQUIRED': 'api.auth.authRequired',
  'TENANT.ACCESS_DENIED': 'api.auth.tenantAccessDenied',
  'COMMON.BAD_REQUEST': 'api.auth.badRequest',
  'COMMON.RATE_LIMITED': 'api.auth.rateLimited',
  'COMMON.UNAVAILABLE': 'api.auth.unavailable',
} as const

interface HttpAuth {
  getSessionVersion: () => number
  getAccessToken: () => Promise<string | null>
  refreshSession: (rejectedAccessToken?: string) => Promise<string | null>
  onSessionExpired: (version: number) => Promise<void>
}
interface AuthRequestConfig extends InternalAxiosRequestConfig {
  _authVersion?: number
  _authRetried?: boolean
}
let authHandlers: HttpAuth | undefined
export const configureHttpAuth = (handlers: HttpAuth) => {
  authHandlers = handlers
  return () => {
    if (authHandlers === handlers) authHandlers = undefined
  }
}

export const httpClient = axios.create({
  baseURL: apiBaseUrl,
  timeout: 15000,
  withCredentials: false,
  // Fetch 适配器使 withCredentials: false 同样覆盖同源 Cookie，并保留禁止缓存行为。
  adapter: 'fetch',
  fetchOptions: { cache: 'no-store' },
})

const requiresAuth = (config: InternalAxiosRequestConfig): boolean => {
  const target = new URL(httpClient.getUri(config), window.location.origin)
  const apiOrigin = new URL(apiBaseUrl || '/', window.location.origin).origin
  const path = target.pathname.replace(/\/+$/, '')
  return (
    target.origin === apiOrigin &&
    !path.endsWith('/api/v1/auth/login') &&
    !path.endsWith('/api/v1/auth/refresh')
  )
}

const assertRequestActive = (config: AuthRequestConfig, handlers: HttpAuth, version: number) => {
  if (config.signal?.aborted || handlers.getSessionVersion() !== version) {
    throw new CanceledError(t('api.auth.cancelled'))
  }
}

httpClient.interceptors.request.use(
  async (config: AuthRequestConfig) => {
    config.headers.set('Accept', 'application/json')
    config.headers.set('Accept-Language', locale.value)
    if (config.data !== undefined) config.headers.set('Content-Type', 'application/json')
    const handlers = authHandlers
    if (handlers && requiresAuth(config)) {
      const version = config._authVersion ?? handlers.getSessionVersion()
      assertRequestActive(config, handlers, version)
      config._authVersion = version
      let token: string | null
      try {
        token = await handlers.getAccessToken()
      } catch (error) {
        await handlers.onSessionExpired(version)
        throw error
      }
      if (!token) {
        await handlers.onSessionExpired(version)
        throw new CanceledError(t('api.auth.sessionExpired'))
      }
      assertRequestActive(config, handlers, version)
      config.headers.set('Authorization', `Bearer ${token}`)
    }
    return config
  },
  (error: unknown) => Promise.reject(error),
)

httpClient.interceptors.response.use(
  (response) => {
    const payload: unknown = response.data
    if (!isRecord(payload) || payload.code !== 200 || !('data' in payload)) {
      throw new Error(t('api.invalidResponse', { service: t('service.auth') }))
    }
    // 保留 AxiosResponse 类型与 HTTP 元信息，data 统一解包为 IAM 业务数据。
    response.data = payload.data
    if ('pagination' in payload) {
      ;(response as ApiResponse<unknown>).pagination = payload.pagination
    }
    return response
  },
  async (error: unknown) => {
    if (axios.isCancel(error)) return Promise.reject(error)
    if (!axios.isAxiosError(error)) return Promise.reject(error)
    const config = error.config as AuthRequestConfig | undefined
    const handlers = authHandlers
    if (error.response?.status === 401 && config && handlers && requiresAuth(config)) {
      const version = config._authVersion ?? handlers.getSessionVersion()
      assertRequestActive(config, handlers, version)
      if (config._authRetried) {
        await handlers.onSessionExpired(version)
      } else {
        // 原请求只允许恢复一次；刷新端点自身不经过此分支。
        config._authRetried = true
        const authorization = config.headers.get('Authorization')
        const rejectedToken =
          typeof authorization === 'string' ? authorization.replace(/^Bearer /, '') : undefined
        let token: string | null
        try {
          token = await handlers.refreshSession(rejectedToken)
        } catch (refreshError) {
          await handlers.onSessionExpired(version)
          throw refreshError
        }
        if (!token) {
          await handlers.onSessionExpired(version)
          throw new CanceledError(t('api.auth.sessionExpired'))
        }
        assertRequestActive(config, handlers, version)
        config.headers.set('Authorization', `Bearer ${token}`)
        return httpClient.request(config)
      }
    }
    if (error.response) {
      const { status, headers } = error.response
      const payload: unknown = error.response.data
      const code = isRecord(payload) && typeof payload.code === 'string' ? payload.code : undefined
      const retryAfter = Number(
        headers instanceof AxiosHeaders
          ? headers.get('Retry-After')
          : (headers['retry-after'] ?? headers['Retry-After']),
      )
      const mappedKey = code ? errorMessageKeys[code as keyof typeof errorMessageKeys] : undefined
      const message =
        (mappedKey ? t(mappedKey) : undefined) ||
        (status === 429
          ? t('api.auth.rateLimited')
          : status >= 500
            ? t('api.auth.unavailable')
            : t('api.auth.genericFailure'))
      // 不将携带请求凭据的 Axios config/request 放入业务错误对象。
      return Promise.reject(
        Object.assign(new Error(message), {
          status,
          code,
          requestId:
            isRecord(payload) && typeof payload.request_id === 'string'
              ? payload.request_id
              : undefined,
          retryAfter: Number.isInteger(retryAfter) && retryAfter > 0 ? retryAfter : undefined,
        } satisfies Omit<ApiError, 'name' | 'message'>),
      )
    }
    if (error.code === 'ECONNABORTED' || error.code === 'ETIMEDOUT') {
      return Promise.reject(new Error(t('api.auth.timeout')))
    }
    if (error.code === 'ERR_NETWORK' || error.request) {
      return Promise.reject(new Error(t('api.auth.network')))
    }
    return Promise.reject(error)
  },
)

export const postJson = async (
  path: string,
  body: unknown,
  signal?: AbortSignal,
): Promise<unknown> => {
  const response = await httpClient.post<unknown>(path, body, { signal })
  return response.data
}
