import { httpClient } from './client'
import type { ApiError, ApiResponse } from './client'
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

const invalidResponse = (service = '租户角色') =>
  new Error(`${service}服务响应格式异常，请稍后重试。`)
const permissionCodePattern = /^[a-z0-9_-]+:[a-z0-9_-]+:[a-z0-9_-]+$/

export const isTenantRole = (value: unknown): value is Role =>
  isRole(value) && typeof value.tenant_id === 'string' && isRoleId(value.tenant_id)

const isTenantPermission = (value: unknown): value is Permission =>
  isRolePermission(value) && value.scope === 'tenant' && value.status === 'active'

const rolePath = (id: string): string => {
  if (!isRoleId(id)) throw new Error('角色 ID 格式不正确。')
  return `/api/v1/tenant/roles/${id}`
}

const readRole = (value: unknown): Role => {
  if (!isTenantRole(value)) throw invalidResponse()
  return value
}

const readPermissions = (value: unknown): Permission[] => {
  if (!Array.isArray(value) || !value.every(isTenantPermission)) {
    throw invalidResponse('租户权限')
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
      throw invalidResponse('租户权限')
    }
    for (const permission of response.data) {
      if (seen.has(permission.code)) continue
      seen.add(permission.code)
      permissions.push(permission)
    }
    totalPages = Math.max(1, response.pagination.total_pages)
    if (!response.pagination.has_next) break
    if (page >= totalPages) throw invalidResponse('租户权限')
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
  if (!codes.length) throw new Error('请至少选择一个权限。')
  if (codes.some((code) => !permissionCodePattern.test(code))) throw new Error('权限码格式不正确。')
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
  if (!isRoleId(permissionId)) throw new Error('权限 ID 格式不正确。')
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
  if (api?.code === 'ROLE.CODE_CONFLICT') message = '该角色编码已存在，请使用其他编码。'
  else if (api?.code === 'ROLE.SYSTEM_PROTECTED') message = '系统角色受保护，不能修改、停用或删除。'
  else if (api?.code === 'ROLE.IN_USE')
    message = '该角色仍被成员分配，无法删除；请先解除相关分配后再试。'
  else if (api?.code === 'ROLE.VERSION_CONFLICT')
    message = '该角色已被其他管理员修改，请刷新后重试。'
  else if (api?.code === 'PERMISSION.NOT_ASSIGNABLE')
    message = '所选权限当前不可分配，请刷新权限列表后重试。'
  else if (api?.code === 'PERMISSION.NOT_FOUND')
    message = '所选权限不存在或已失效，请刷新权限列表后重试。'
  else if (api?.code === 'ROLE.NOT_FOUND' || api?.status === 404)
    message = '该角色不存在或已不属于当前租户，请刷新列表。'
  else if (api?.code === 'ROLE.ASSIGNMENT_TARGET_INVALID')
    message = '目标成员不满足权限分配要求，请检查后重试。'
  else if (api?.code === 'TENANT.ACCESS_DENIED' || api?.status === 403)
    message = '没有执行此操作的权限，请联系租户管理员。'
  else if (api?.status === 429) message = '操作过于频繁，请稍后重试。'
  else if (api?.status === 400 || api?.status === 422)
    message = '角色信息不符合要求，请检查后重试。'
  else if (api?.status && api.status >= 500) message = '角色服务暂不可用，请稍后重试。'
  else if (error instanceof Error && error.message.includes('响应格式异常')) message = error.message
  else message = '请求未完成，请检查网络后重试；若刚提交过变更，可先刷新列表确认结果。'
  return api?.requestId ? `${message}（请求 ID：${api.requestId}）` : message
}
