import { computed, shallowRef } from 'vue'
import { defineStore } from 'pinia'
import { refreshAccessToken, submitLogin } from '@/api/auth'
import { isRecord } from '@/api/client'
import type { LoginCredentials } from '@/types/login'
import { isTenantId } from '@/types/login'

export const AUTH_SESSION_KEY = 'jade-scaffold:auth:v1'
interface AuthSession {
  username: string
  tenantId?: string
  accessToken: string
  refreshToken: string
  accessExpiresAt: number
  refreshExpiresAt: number
}

const readSession = (): AuthSession | null => {
  try {
    const value: unknown = JSON.parse(window.sessionStorage.getItem(AUTH_SESSION_KEY) ?? 'null')
    if (
      isRecord(value) &&
      typeof value.username === 'string' &&
      value.username.trim() &&
      (value.tenantId === undefined ||
        (typeof value.tenantId === 'string' && isTenantId(value.tenantId))) &&
      typeof value.accessToken === 'string' &&
      value.accessToken &&
      typeof value.refreshToken === 'string' &&
      value.refreshToken &&
      typeof value.accessExpiresAt === 'number' &&
      Number.isSafeInteger(value.accessExpiresAt) &&
      typeof value.refreshExpiresAt === 'number' &&
      Number.isSafeInteger(value.refreshExpiresAt) &&
      value.refreshExpiresAt > Date.now()
    ) {
      return {
        username: value.username,
        tenantId: value.tenantId,
        accessToken: value.accessToken,
        refreshToken: value.refreshToken,
        accessExpiresAt: value.accessExpiresAt,
        refreshExpiresAt: value.refreshExpiresAt,
      }
    }
  } catch {
    // 存储不可用或内容损坏时从未登录状态开始。
  }
  try {
    window.sessionStorage.removeItem(AUTH_SESSION_KEY)
  } catch {
    // 浏览器禁用存储时无需额外处理。
  }
  return null
}

export const useAuthStore = defineStore('auth', () => {
  const session = shallowRef<AuthSession | null>(readSession())
  const username = computed(() => session.value?.username ?? '')
  const hasSession = computed(() => session.value !== null)
  let revision = 0
  let refreshing: Promise<string | null> | undefined

  const saveSession = (value: AuthSession | null) => {
    session.value = value
    try {
      if (value) window.sessionStorage.setItem(AUTH_SESSION_KEY, JSON.stringify(value))
      else window.sessionStorage.removeItem(AUTH_SESSION_KEY)
    } catch {
      // 存储受限时会话仅在内存保留，刷新页面后需重新登录。
      try {
        window.sessionStorage.removeItem(AUTH_SESSION_KEY)
      } catch {
        // 浏览器完全禁用存储时保持内存状态。
      }
    }
  }
  const logout = () => {
    revision += 1
    refreshing = undefined
    saveSession(null)
  }
  const login = async (credentials: LoginCredentials, signal: AbortSignal): Promise<boolean> => {
    const current = ++revision
    refreshing = undefined
    const startedAt = Date.now()
    const tokens = await submitLogin(credentials, signal)
    if (signal.aborted || current !== revision) return false
    saveSession({
      username: credentials.username.trim(),
      tenantId: credentials.tenant.trim() || undefined,
      accessToken: tokens.access_token,
      refreshToken: tokens.refresh_token,
      accessExpiresAt: startedAt + tokens.expires_in * 1000,
      refreshExpiresAt: startedAt + tokens.refresh_expires_in * 1000,
    })
    return true
  }
  const getSessionVersion = () => revision
  // 401 强制刷新；同一会话中迟到的旧 Token 响应直接复用已刷新的 Token。
  const refreshSession = async (rejectedAccessToken?: string): Promise<string | null> => {
    const snapshot = session.value
    if (!snapshot) return null
    if (snapshot.refreshExpiresAt <= Date.now()) {
      saveSession(null)
      return null
    }
    if (refreshing) return refreshing
    if (
      rejectedAccessToken &&
      snapshot.accessToken !== rejectedAccessToken &&
      snapshot.accessExpiresAt > Date.now() + 30000
    )
      return snapshot.accessToken
    const current = revision
    const startedAt = Date.now()
    const pending = (async () => {
      try {
        const tokens = await refreshAccessToken(snapshot.refreshToken)
        if (current !== revision) return null
        saveSession({
          ...snapshot,
          accessToken: tokens.access_token,
          accessExpiresAt: startedAt + tokens.expires_in * 1000,
        })
        return tokens.access_token
      } catch (error) {
        if (current !== revision) return null
        // 保留版本供 HTTP 层判断并统一登出，避免误清除新登录的会话。
        saveSession(null)
        throw error
      } finally {
        if (current === revision) refreshing = undefined
      }
    })()
    refreshing = pending
    return pending
  }

  const getAccessToken = async (): Promise<string | null> => {
    const snapshot = session.value
    if (!snapshot) return null
    if (snapshot.refreshExpiresAt <= Date.now()) {
      saveSession(null)
      return null
    }
    if (snapshot.accessExpiresAt > Date.now() + 30000) return snapshot.accessToken
    return refreshSession()
  }

  return { username, hasSession, login, logout, getSessionVersion, getAccessToken, refreshSession }
})
