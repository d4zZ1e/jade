import { httpClient, isInvalidResponseError } from './client'
import type { ApiError, ApiResponse } from './client'
import { t } from '@/i18n'
import { isRole, isRolePagination, isRolePermission } from './roles'
import {
  isRoleId,
  normalizeRoleCode,
  type Permission,
  type Role,
  type RoleInput,
  type RoleQuery,
  type RoleUpdate,
} from '@/types/role'

const invalidResponse = (
  serviceKey: 'service.tenantRole' | 'service.tenantPermission' = 'service.tenantRole',
) => new Error(t('api.invalidResponse', { service: t(serviceKey) }))
const permissionCodePattern = /^[a-z0-9_-]+:[a-z0-9_-]+:[a-z0-9_-]+$/

export const isTenantRole = (value: unknown): value is Role =>
  isRole(value) && typeof value.tenant_id === 'string' && isRoleId(value.tenant_id)

const isTenantPermission = (value: unknown): value is Permission =>
  isRolePermission(value) && value.scope === 'tenant' && value.status === 'active'

const rolePath = (id: string): string => {
  if (!isRoleId(id)) throw new Error(t('api.invalidId.role'))
  return `/api/v1/tenant/roles/${id}`
}

const readRole = (value: unknown): Role => {
  if (!isTenantRole(value)) throw invalidResponse()
  return value
}

const readPermissions = (value: unknown): Permission[] => {
  if (!Array.isArray(value) || !value.every(isTenantPermission)) {
    throw invalidResponse('service.tenantPermission')
  }
  return value
}

export const listTenantRoles = async (query: RoleQuery, signal?: AbortSignal) => {
  const response = await httpClient.get<unknown, ApiResponse<unknown>>('/api/v1/tenant/roles', {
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
    !response.data.every(isTenantRole) ||
    !isRolePagination(response.pagination)
  ) {
    throw invalidResponse()
  }
  return { items: response.data, pagination: response.pagination }
}

export const listTenantPermissions = async (signal?: AbortSignal): Promise<Permission[]> => {
  const permissions: Permission[] = []
  const seen = new Set<string>()
  let page = 1
  let totalPages = 1
  while (page <= totalPages) {
    const response = await httpClient.get<unknown, ApiResponse<unknown>>(
      '/api/v1/tenant/permissions',
      {
        params: {
          page,
          page_size: 100,
          sort: 'resource_code,action,code',
        },
        signal,
      },
    )
    if (
      !Array.isArray(response.data) ||
      !response.data.every(isTenantPermission) ||
      !isRolePagination(response.pagination)
    ) {
      throw invalidResponse('service.tenantPermission')
    }
    for (const permission of response.data) {
      if (seen.has(permission.code)) continue
      seen.add(permission.code)
      permissions.push(permission)
    }
    totalPages = Math.max(1, response.pagination.total_pages)
    if (!response.pagination.has_next) break
    if (page >= totalPages) throw invalidResponse('service.tenantPermission')
    page += 1
  }
  return permissions
}

export const getTenantRole = async (id: string, signal?: AbortSignal): Promise<Role> => {
  const response = await httpClient.get<unknown>(rolePath(id), { signal })
  return readRole(response.data)
}

export const createTenantRole = async (input: RoleInput, signal?: AbortSignal): Promise<Role> => {
  const description = input.description.trim()
  const response = await httpClient.post<unknown>(
    '/api/v1/tenant/roles',
    {
      code: normalizeRoleCode(input.code),
      name: input.name.trim(),
      ...(description ? { description } : {}),
    },
    { signal },
  )
  return readRole(response.data)
}

export const grantTenantRolePermissions = async (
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

export const listTenantRolePermissions = async (
  id: string,
  signal?: AbortSignal,
): Promise<Permission[]> => {
  const response = await httpClient.get<unknown>(`${rolePath(id)}/permissions`, { signal })
  return readPermissions(response.data)
}

export const revokeTenantRolePermission = async (
  id: string,
  permissionId: string,
  signal?: AbortSignal,
): Promise<void> => {
  const basePath = rolePath(id)
  if (!isRoleId(permissionId)) throw new Error(t('api.invalidId.permission'))
  const response = await httpClient.delete<unknown>(`${basePath}/permissions/${permissionId}`, {
    signal,
  })
  if (response.data !== null) throw invalidResponse()
}

export const updateTenantRole = async (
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

export const deleteTenantRole = async (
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

export const tenantRoleErrorMessage = (error: unknown): string => {
  const api = error as Partial<ApiError> | null
  let message: string
  if (api?.code === 'ROLE.CODE_CONFLICT') message = t('api.role.codeConflict')
  else if (api?.code === 'ROLE.SYSTEM_PROTECTED') message = t('api.role.systemProtected')
  else if (api?.code === 'ROLE.IN_USE') message = t('api.tenantRole.inUse')
  else if (api?.code === 'ROLE.VERSION_CONFLICT') message = t('api.role.versionConflict')
  else if (api?.code === 'PERMISSION.NOT_ASSIGNABLE') message = t('api.permission.notAssignable')
  else if (api?.code === 'PERMISSION.NOT_FOUND') message = t('api.permission.notFound')
  else if (api?.code === 'ROLE.NOT_FOUND' || api?.status === 404)
    message = t('api.tenantRole.notFound')
  else if (api?.code === 'ROLE.ASSIGNMENT_TARGET_INVALID')
    message = t('api.tenantRole.assignmentTargetInvalid')
  else if (api?.code === 'TENANT.ACCESS_DENIED' || api?.status === 403)
    message = t('api.tenantRole.forbidden')
  else if (api?.status === 429) message = t('api.role.tooFrequent')
  else if (api?.status === 400 || api?.status === 422) message = t('api.role.invalid')
  else if (api?.status && api.status >= 500) message = t('api.role.unavailable')
  else if (isInvalidResponseError(error)) message = error.message
  else message = t('api.role.network')
  return api?.requestId ? `${message}${t('common.requestId', { id: api.requestId })}` : message
}
