import { isRecord, postJson } from './client'
import type { AccessTokens, LoginCredentials, LoginRequest, LoginTokens } from '@/types/login'

export const isAccessTokens = (value: unknown): value is AccessTokens =>
  isRecord(value) &&
  value.token_type === 'Bearer' &&
  typeof value.access_token === 'string' &&
  value.access_token.length > 0 &&
  typeof value.expires_in === 'number' &&
  Number.isSafeInteger(value.expires_in) &&
  value.expires_in > 0

export const submitLogin = async (
  credentials: LoginCredentials,
  signal: AbortSignal,
): Promise<LoginTokens> => {
  const request: LoginRequest = {
    username: credentials.username.trim(),
    password: credentials.password,
    ...(credentials.tenant.trim() ? { tenant_id: credentials.tenant.trim() } : {}),
  }
  const data = await postJson('/api/v1/auth/login', request, signal)
  if (
    !isAccessTokens(data) ||
    !isRecord(data) ||
    typeof data.refresh_token !== 'string' ||
    !data.refresh_token ||
    typeof data.refresh_expires_in !== 'number' ||
    !Number.isSafeInteger(data.refresh_expires_in) ||
    data.refresh_expires_in <= 0
  ) {
    throw new Error('认证服务响应格式异常，请稍后重试。')
  }
  return {
    token_type: data.token_type,
    access_token: data.access_token,
    expires_in: data.expires_in,
    refresh_token: data.refresh_token,
    refresh_expires_in: data.refresh_expires_in,
  }
}

export const refreshAccessToken = async (refreshToken: string): Promise<AccessTokens> => {
  const data = await postJson('/api/v1/auth/refresh', { refresh_token: refreshToken })
  if (!isAccessTokens(data)) throw new Error('认证服务响应格式异常，请稍后重试。')
  return data
}
