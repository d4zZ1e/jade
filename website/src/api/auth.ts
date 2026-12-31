import { isRecord, postJson } from './client'
import { isTenantId } from '@/types/login'
import type {
  AccessTokens,
  AuthContext,
  AuthTenant,
  LoginCredentials,
  LoginRequest,
  LoginResponse,
} from '@/types/login'

export const isAccessTokens = (value: unknown): value is AccessTokens =>
  isRecord(value) &&
  value.token_type === 'Bearer' &&
  typeof value.access_token === 'string' &&
  value.access_token.length > 0 &&
  typeof value.expires_in === 'number' &&
  Number.isSafeInteger(value.expires_in) &&
  value.expires_in > 0

const isAuthTenant = (value: unknown): value is AuthTenant =>
  isRecord(value) &&
  typeof value.id === 'string' &&
  isTenantId(value.id) &&
  typeof value.code === 'string' &&
  value.code.length > 0 &&
  typeof value.name === 'string' &&
  value.name.length > 0

export const isAuthContext = (value: unknown): value is AuthContext => {
  if (
    !isRecord(value) ||
    typeof value.user_id !== 'string' ||
    !isTenantId(value.user_id) ||
    typeof value.username !== 'string' ||
    !value.username.trim() ||
    !(value.display_name === null || typeof value.display_name === 'string') ||
    typeof value.is_platform_admin !== 'boolean' ||
    !(
      value.current_tenant_id === null ||
      (typeof value.current_tenant_id === 'string' && isTenantId(value.current_tenant_id))
    ) ||
    !Array.isArray(value.tenants) ||
    !value.tenants.every(isAuthTenant)
  )
    return false
  const ids = new Set(value.tenants.map((tenant) => tenant.id))
  if (ids.size !== value.tenants.length) return false
  if (
    value.current_tenant_id !== null &&
    !value.tenants.some((tenant) => tenant.id === value.current_tenant_id)
  )
    return false
  return true
}

const parseLoginResponse = (data: unknown): LoginResponse => {
  if (
    !isAccessTokens(data) ||
    !isRecord(data) ||
    typeof data.refresh_token !== 'string' ||
    !data.refresh_token ||
    typeof data.refresh_expires_in !== 'number' ||
    !Number.isSafeInteger(data.refresh_expires_in) ||
    data.refresh_expires_in <= 0 ||
    !isAuthContext(data.auth_context)
  ) {
    throw new Error('认证服务响应格式异常，请稍后重试。')
  }
  return {
    token_type: data.token_type,
    access_token: data.access_token,
    expires_in: data.expires_in,
    refresh_token: data.refresh_token,
    refresh_expires_in: data.refresh_expires_in,
    auth_context: data.auth_context,
  }
}

export const submitLogin = async (
  credentials: LoginCredentials,
  signal: AbortSignal,
): Promise<LoginResponse> => {
  const request: LoginRequest = {
    username: credentials.username.trim(),
    password: credentials.password,
  }
  const data = await postJson('/api/v1/auth/login', request, signal)
  return parseLoginResponse(data)
}

export const switchTenant = async (
  tenantId: string,
  signal?: AbortSignal,
): Promise<LoginResponse> => {
  if (!isTenantId(tenantId)) throw new Error('请选择有效的租户。')
  const data = await postJson('/api/v1/auth/switch-tenant', { tenant_id: tenantId }, signal)
  return parseLoginResponse(data)
}

export const refreshAccessToken = async (refreshToken: string): Promise<AccessTokens> => {
  const data = await postJson('/api/v1/auth/refresh', { refresh_token: refreshToken })
  if (!isAccessTokens(data)) throw new Error('认证服务响应格式异常，请稍后重试。')
  return data
}
