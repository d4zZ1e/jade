import { httpClient, isRecord } from './client'
import type { ApiError, ApiResponse } from './client'
import {
  isRoleId,
  normalizeRoleCode,
  type Pagination,
  type Role,
  type RoleInput,
  type RoleQuery,
  type RoleUpdate,
} from '@/types/role'

const invalidResponse = () => new Error('角色服务响应格式异常，请稍后重试。')

const isRole = (value: unknown): value is Role =>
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

const isPagination = (value: unknown): value is Pagination =>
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

const rolePath = (id: string): string => {
  if (!isRoleId(id)) throw new Error('角色 ID 格式不正确。')
  return `/api/v1/platform/roles/${id}`
}
const readRole = (value: unknown): Role => {
  if (!isRole(value)) throw invalidResponse()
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
    !isPagination(response.pagination)
  ) {
    throw invalidResponse()
  }
  return { items: response.data, pagination: response.pagination }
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
  if (api?.code === 'ROLE.CODE_CONFLICT') message = '该角色编码已存在，请使用其他编码。'
  else if (api?.code === 'ROLE.SYSTEM_PROTECTED') message = '系统角色受保护，不能修改、停用或删除。'
  else if (api?.code === 'ROLE.IN_USE')
    message = '该角色仍被分配，无法删除；请先解除相关分配后再试。'
  else if (api?.code === 'ROLE.VERSION_CONFLICT')
    message = '该角色已被其他管理员修改，请刷新后重试。'
  else if (api?.status === 403) message = '没有执行此操作的权限，请联系平台管理员。'
  else if (api?.status === 404) message = '该角色不存在或已不可访问，请刷新列表。'
  else if (api?.status === 429) message = '操作过于频繁，请稍后重试。'
  else if (api?.status === 400 || api?.status === 422)
    message = '角色信息不符合要求，请检查后重试。'
  else if (api?.status && api.status >= 500) message = '角色服务暂不可用，请稍后重试。'
  else if (error instanceof Error && error.message.includes('响应格式异常'))
    message = '角色服务响应格式异常，请稍后重试。'
  else message = '请求未完成，请检查网络后重试；若刚提交过变更，可先刷新列表确认结果。'
  return api?.requestId ? `${message}（请求 ID：${api.requestId}）` : message
}
