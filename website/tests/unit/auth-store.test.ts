import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import * as api from '@/api/auth'
import { AUTH_SESSION_KEY, useAuthStore } from '@/stores/auth'
import type { AccessTokens, LoginTokens } from '@/types/login'

const credentials = { tenant: '', username: ' jade ', password: 'test value' }
const tokens: LoginTokens = {
  token_type: 'Bearer',
  access_token: 'test-access',
  expires_in: 86400,
  refresh_token: 'test-refresh',
  refresh_expires_in: 1296000,
}
const defer = <T>() => {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { resolve, promise }
}
const login = async () => {
  vi.spyOn(api, 'submitLogin').mockResolvedValue(tokens)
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
  it('仅在标签页保存令牌，刷新页面可恢复，退出清除', async () => {
    const auth = await login()
    expect(auth.username).toBe('jade')
    expect(await auth.getAccessToken()).toBe('test-access')
    const saved = sessionStorage.getItem(AUTH_SESSION_KEY)!
    expect(saved).not.toContain(credentials.password)
    expect(saved).not.toContain('password')
    expect(localStorage.length).toBe(0)
    setActivePinia(createPinia())
    const restored = useAuthStore()
    expect(restored.hasSession).toBe(true)
    expect(await restored.getAccessToken()).toBe('test-access')
    restored.logout()
    expect(restored.hasSession).toBe(false)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it.each(['invalid JSON', '{}', JSON.stringify({ username: 'jade', refreshExpiresAt: 1 })])(
    '损坏或过期存储 %s 安全回退',
    (raw) => {
      sessionStorage.setItem(AUTH_SESSION_KEY, raw)
      expect(useAuthStore().hasSession).toBe(false)
      expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
    },
  )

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
    const auth = await login()
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).not.toBe(null)
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('quota exceeded')
    })
    await auth.login({ ...credentials, username: 'other' }, new AbortController().signal)
    expect(auth.username).toBe('other')
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })

  it('Access Token 将过期时合并并发刷新，保留原 Refresh Token 与到期时间', async () => {
    const auth = await login()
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
    await auth.login({ ...credentials, username: 'other' }, new AbortController().signal)
    completion.resolve({ token_type: 'Bearer', access_token: 'stale-access', expires_in: 86400 })
    expect(await pending).toBe(null)
    expect(auth.username).toBe('other')
    expect(await auth.getAccessToken()).toBe('test-access')
  })
})
