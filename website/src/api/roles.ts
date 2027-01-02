import { httpClient, isInvalidResponseError, isRecord } from './client'
import type { ApiError, ApiResponse } from './client'
import { t } from '@/i18n'
import {
  isRoleId,
  normalizeRoleCode,
  type Permission,
  type Pagination,
  type Role,
  type RoleInput,
  type RoleQuery,
  type RoleUpdate,
} from '@/types/role'

const invalidResponse = (serviceKey: 'service.role' | 'service.permission' = 'service.role') =>
  new Error(t('api.invalidResponse', { service: t(serviceKey) }))
const permissionCodePattern = /^[a-z0-9_-]+:[a-z0-9_-]+:[a-z0-9_-]+$/

export const isRole = (value: unknown): value is Role =>
  isRecord(value) &&
  typeof value.id === 'string' &&
  isRoleId(value.id) &&
  (value.tenant_id === null ||
    (typeof value.tenant_id === 'string' && isRoleId(value.tenant_id))) &&
  typeof value.code === 'string' &&
  typeof value.name === 'string' &&
  (value.description === null || typeof value.description === 'string') &&
  (value.status === 'active' || value.status === 'disabled') &&
  typeof value.is_system === 'boolean' &&
  typeof value.created_at === 'string' &&
  Number.isFinite(Date.parse(value.created_at)) &&
  typeof value.updated_at === 'string' &&
  Number.isFinite(Date.parse(value.updated_at)) &&
  Number.isSafeInteger(value.version) &&
  Number(value.version) >= 1

export const isRolePagination = (value: unknown): value is Pagination =>
  isRecord(value) &&
  Number.isSafeInteger(value.page) &&
  Number(value.page) >= 1 &&
  Number.isSafeInteger(value.page_size) &&
  Number(value.page_size) >= 1 &&
  Number(value.page_size) <= 100 &&
  Number.isSafeInteger(value.total) &&
  Number(value.total) >= 0 &&
  Number.isSafeInteger(value.total_pages) &&
  Number(value.total_pages) >= 0 &&
  typeof value.has_next === 'boolean'

export const isRolePermission = (value: unknown): value is Permission =>
  isRecord(value) &&
  typeof value.id === 'string' &&
  isRoleId(value.id) &&
  typeof value.resource_id === 'string' &&
  isRoleId(value.resource_id) &&
  typeof value.resource_code === 'string' &&
  value.resource_code.length > 0 &&
  (value.scope === 'platform' || value.scope === 'tenant') &&
  typeof value.action === 'string' &&
  value.action.length > 0 &&
  typeof value.code === 'string' &&
  permissionCodePattern.test(value.code) &&
  (value.status === 'active' || value.status === 'disabled') &&
  (value.description === null || typeof value.description === 'string') &&
  typeof value.created_at === 'string' &&
  Number.isFinite(Date.parse(value.created_at)) &&
  typeof value.updated_at === 'string' &&
  Number.isFinite(Date.parse(value.updated_at))

const rolePath = (id: string): string => {
  if (!isRoleId(id)) throw new Error(t('api.invalidId.role'))
  return `/api/v1/platform/roles/${id}`
}
const readRole = (value: unknown): Role => {
  if (!isRole(value)) throw invalidResponse()
  return value
}
const readPermissions = (value: unknown): Permission[] => {
  if (!Array.isArray(value) || !value.every(isRolePermission))
    throw invalidResponse('service.permission')
  return value
}

export const listRoles = async (query: RoleQuery, signal?: AbortSignal) => {
  const response = await httpClient.get<unknown, ApiResponse<unknown>>('/api/v1/platform/roles', {
    params: {
      page: query.page,
      page_size: query.page_size,
      sort: query.sort,
      ...(query.status ? { status: query.status } : {}),
    },
    signal,
  })
  if (
    !Array.isArray(response.data) ||
    !response.data.every(isRole) ||
    !isRolePagination(response.pagination)
  ) {
    throw invalidResponse()
  }
  return { items: response.data, pagination: response.pagination }
}

export const listPlatformPermissions = async (signal?: AbortSignal): Promise<Permission[]> => {
  const permissions: Permission[] = []
  const seen = new Set<string>()
  let page = 1
  let totalPages = 1
  while (page <= totalPages) {
    const response = await httpClient.get<unknown, ApiResponse<unknown>>(
      '/api/v1/platform/permissions',
      {
        params: {
          page,
          page_size: 100,
          sort: 'resource_code,action,code',
          scope: 'platform',
          status: 'active',
        },
        signal,
      },
    )
    if (
      !Array.isArray(response.data) ||
      !response.data.every(
        (permission): permission is Permission =>
          isRolePermission(permission) &&
          permission.scope === 'platform' &&
          permission.status === 'active',
      ) ||
      !isRolePagination(response.pagination)
    ) {
      throw invalidResponse('service.permission')
    }
    for (const permission of response.data) {
      if (seen.has(permission.code)) continue
      seen.add(permission.code)
      permissions.push(permission)
    }
    totalPages = Math.max(1, response.pagination.total_pages)
    if (!response.pagination.has_next) break
    if (page >= totalPages) throw invalidResponse('service.permission')
    page += 1
  }
  return permissions
}

export const getRole = async (id: string, signal?: AbortSignal): Promise<Role> => {
  const response = await httpClient.get<unknown>(rolePath(id), { signal })
  return readRole(response.data)
}

export const createRole = async (input: RoleInput, signal?: AbortSignal): Promise<Role> => {
  const description = input.description.trim()
  const response = await httpClient.post<unknown>(
    '/api/v1/platform/roles',
    {
      code: normalizeRoleCode(input.code),
      name: input.name.trim(),
      ...(description ? { description } : {}),
    },
    { signal },
  )
  return readRole(response.data)
}

export const grantRolePermissions = async (
  id: string,
  permissionCodes: readonly string[],
  signal?: AbortSignal,
): Promise<Permission[]> => {
  const path = rolePath(id)
  const codes = [...new Set(permissionCodes)]
  if (!codes.length) throw new Error(t('api.role.selectPermission'))
  if (codes.some((code) => !permissionCodePattern.test(code)))
    throw new Error(t('api.role.invalidPermissionCode'))
  const response = await httpClient.post<unknown>(
    `${path}/permissions`,
    { permission_codes: codes },
    { signal },
  )
  return readPermissions(response.data)
}

export const listRolePermissions = async (
  id: string,
  signal?: AbortSignal,
): Promise<Permission[]> => {
  const response = await httpClient.get<unknown>(`${rolePath(id)}/permissions`, { signal })
  const permissions = readPermissions(response.data)
  if (
    permissions.some(
      (permission) => permission.scope !== 'platform' || permission.status !== 'active',
    )
  ) {
    throw invalidResponse('service.permission')
  }
  return permissions
}

export const revokeRolePermission = async (
  id: string,
  permissionId: string,
  signal?: AbortSignal,
): Promise<void> => {
  const basePath = rolePath(id)
  if (!isRoleId(permissionId)) throw new Error(t('api.invalidId.permission'))
  const path = `${basePath}/permissions/${permissionId}`
  const response = await httpClient.delete<unknown>(path, { signal })
  if (response.data !== null) throw invalidResponse()
}

export const updateRole = async (
  id: string,
  input: RoleUpdate,
  signal?: AbortSignal,
): Promise<Role> => {
  const response = await httpClient.patch<unknown>(
    rolePath(id),
    {
      version: input.version,
      ...(input.name !== undefined ? { name: input.name.trim() } : {}),
      ...(input.description !== undefined
        ? {
            description: input.description === null ? null : input.description.trim() || null,
          }
        : {}),
      ...(input.status !== undefined ? { status: input.status } : {}),
    },
    { signal },
  )
  return readRole(response.data)
}

export const deleteRole = async (
  id: string,
  version: number,
  signal?: AbortSignal,
): Promise<void> => {
  const response = await httpClient.delete<unknown>(rolePath(id), {
    params: { version },
    signal,
  })
  if (response.data !== null) throw invalidResponse()
}

export const roleErrorMessage = (error: unknown): string => {
  const api = error as Partial<ApiError> | null
  let message: string
  if (api?.code === 'ROLE.CODE_CONFLICT') message = t('api.role.codeConflict')
  else if (api?.code === 'ROLE.SYSTEM_PROTECTED') message = t('api.role.systemProtected')
  else if (api?.code === 'ROLE.IN_USE') message = t('api.role.inUse')
  else if (api?.code === 'ROLE.VERSION_CONFLICT') message = t('api.role.versionConflict')
  else if (api?.code === 'PERMISSION.NOT_ASSIGNABLE') message = t('api.permission.notAssignable')
  else if (api?.code === 'PERMISSION.NOT_FOUND') message = t('api.permission.notFound')
  else if (api?.code === 'ROLE.NOT_FOUND' || api?.status === 404) message = t('api.role.notFound')
  else if (api?.code === 'ROLE.ASSIGNMENT_TARGET_INVALID')
    message = t('api.role.assignmentTargetInvalid')
  else if (api?.status === 403) message = t('api.role.forbidden')
  else if (api?.status === 429) message = t('api.role.tooFrequent')
  else if (api?.status === 400 || api?.status === 422) message = t('api.role.invalid')
  else if (api?.status && api.status >= 500) message = t('api.role.unavailable')
  else if (isInvalidResponseError(error)) message = error.message
  else message = t('api.role.network')
  return api?.requestId ? `${message}${t('common.requestId', { id: api.requestId })}` : message
}
