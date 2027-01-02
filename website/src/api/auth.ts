import { isRecord, postJson } from './client'
import { t } from '@/i18n'
import { isTenantId } from '@/types/login'
import type {
  AccessTokens,
  LoginCredentials,
  LoginRequest,
  LoginResponse,
  Workspace,
  WorkspaceContext,
  WorkspaceUser,
} from '@/types/login'

export const isAccessTokens = (value: unknown): value is AccessTokens =>
  isRecord(value) &&
  value.token_type === 'Bearer' &&
  typeof value.access_token === 'string' &&
  value.access_token.length > 0 &&
  typeof value.expires_in === 'number' &&
  Number.isSafeInteger(value.expires_in) &&
  value.expires_in > 0

export const isWorkspaceUser = (value: unknown): value is WorkspaceUser =>
  isRecord(value) &&
  typeof value.id === 'string' &&
  isTenantId(value.id) &&
  typeof value.name === 'string' &&
  value.name.trim().length > 0

export const isWorkspace = (value: unknown): value is Workspace => {
  if (
    !isRecord(value) ||
    typeof value.id !== 'string' ||
    typeof value.name !== 'string' ||
    !value.name.trim()
  )
    return false
  if (value.scope === 'PLATFORM') return value.id === 'platform' && value.tenantId === undefined
  if (value.scope === 'TENANT')
    return (
      typeof value.tenantId === 'string' &&
      isTenantId(value.tenantId) &&
      value.id === `tenant:${value.tenantId}`
    )
  return false
}

export const isPermissionCodes = (value: unknown): value is string[] =>
  Array.isArray(value) &&
  value.every((code) => typeof code === 'string' && code.trim().length > 0 && code === code.trim())

export const isWorkspaceContext = (value: unknown): value is WorkspaceContext => {
  if (
    !isRecord(value) ||
    !isWorkspaceUser(value.user) ||
    !Array.isArray(value.workspaces) ||
    !value.workspaces.every(isWorkspace) ||
    (value.permissions !== undefined && !isPermissionCodes(value.permissions))
  )
    return false
  const ids = new Set(value.workspaces.map((workspace) => workspace.id))
  if (ids.size !== value.workspaces.length) return false
  return (
    value.defaultWorkspaceId === null ||
    (typeof value.defaultWorkspaceId === 'string' && ids.has(value.defaultWorkspaceId))
  )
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
    !isWorkspaceContext(data)
  ) {
    throw new Error(t('api.invalidResponse', { service: t('service.auth') }))
  }
  return {
    token_type: data.token_type,
    access_token: data.access_token,
    expires_in: data.expires_in,
    refresh_token: data.refresh_token,
    refresh_expires_in: data.refresh_expires_in,
    user: data.user,
    workspaces: data.workspaces,
    defaultWorkspaceId: data.defaultWorkspaceId,
    ...(data.permissions ? { permissions: [...new Set(data.permissions)] } : {}),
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
  if (!isTenantId(tenantId)) throw new Error(t('api.auth.invalidTenant'))
  const data = await postJson('/api/v1/auth/switch-tenant', { tenant_id: tenantId }, signal)
  return parseLoginResponse(data)
}

export const refreshAccessToken = async (refreshToken: string): Promise<AccessTokens> => {
  const data = await postJson('/api/v1/auth/refresh', { refresh_token: refreshToken })
  if (!isAccessTokens(data))
    throw new Error(t('api.invalidResponse', { service: t('service.auth') }))
  return data
}
