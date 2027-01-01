import { afterEach, describe, expect, it, vi } from 'vitest'
import { AxiosError, AxiosHeaders } from 'axios'
import type { InternalAxiosRequestConfig } from 'axios'
import { httpClient } from '@/api/client'
import {
  createTenantRole,
  deleteTenantRole,
  getTenantRole,
  grantTenantRolePermissions,
  listTenantPermissions,
  listTenantRolePermissions,
  listTenantRoles,
  revokeTenantRolePermission,
  tenantRoleErrorMessage,
  updateTenantRole,
} from '@/api/tenant-roles'
import type { Permission, Role } from '@/types/role'

const role: Role = {
  id: '3001',
  tenant_id: '1001',
  code: 'tenant.operator',
  name: '租户运营员',
  description: '管理当前租户日常运营',
  status: 'active',
  is_system: false,
  created_at: '2027-01-01T00:00:00Z',
  updated_at: '2027-01-01T00:00:00Z',
  version: 2,
}
const permission: Permission = {
  id: '5001',
  resource_id: '5000',
  resource_code: 'iam:role',
  scope: 'tenant',
  action: 'read',
  code: 'iam:role:read',
  status: 'active',
  description: '查看租户角色',
  created_at: '2027-01-01T00:00:00Z',
  updated_at: '2027-01-01T00:00:00Z',
}
const permissionCreate: Permission = {
  ...permission,
  id: '5002',
  action: 'create',
  code: 'iam:role:create',
  description: '创建租户角色',
}
const pagination = { page: 1, page_size: 20, total: 1, total_pages: 1, has_next: false }
const originalAdapter = httpClient.defaults.adapter
const makeResponse = (
  config: InternalAxiosRequestConfig,
  data: unknown,
  extra: Record<string, unknown> = {},
  status = 200,
) => ({
  data: JSON.stringify({
    code: 200,
    message: 'success',
    data,
    request_id: 'request-test',
    ...extra,
  }),
  config,
  status,
  statusText: String(status),
  headers: new AxiosHeaders(),
})
const respond = (data: unknown, extra: Record<string, unknown> = {}, status = 200) => {
  const adapter = vi.fn(async (config: InternalAxiosRequestConfig) => {
    const response = makeResponse(config, data, extra, status)
    if (status >= 400) throw new AxiosError('failed', undefined, config, undefined, response)
    return response
  })
  httpClient.defaults.adapter = adapter
  return adapter
}
const respondSequence = (
  payloads: Array<{ data: unknown; extra?: Record<string, unknown>; status?: number }>,
) => {
  let index = 0
  const adapter = vi.fn(async (config: InternalAxiosRequestConfig) => {
    const payload = payloads[Math.min(index++, payloads.length - 1)]!
    const status = payload.status ?? 200
    const response = makeResponse(config, payload.data, payload.extra, status)
    if (status >= 400) throw new AxiosError('failed', undefined, config, undefined, response)
    return response
  })
  httpClient.defaults.adapter = adapter
  return adapter
}
afterEach(() => {
  httpClient.defaults.adapter = originalAdapter
})

describe('租户角色 API 契约', () => {
  it('查询当前租户全部角色并保留分页与取消信号', async () => {
    const adapter = respond([role], { pagination })
    const controller = new AbortController()
    await expect(
      listTenantRoles({ page: 1, page_size: 20, sort: '-created_at' }, controller.signal),
    ).resolves.toEqual({ items: [role], pagination })
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/tenant/roles',
      params: { page: 1, page_size: 20, sort: '-created_at' },
      signal: controller.signal,
    })
    expect(adapter.mock.calls[0]![0].params).not.toHaveProperty('status')

    await listTenantRoles({ page: 1, page_size: 20, sort: '-created_at', status: 'disabled' })
    expect(adapter.mock.calls[1]![0].params).toMatchObject({ status: 'disabled' })
  })

  it('拒绝缺失或非法 tenant_id 的租户角色及损坏分页', async () => {
    respond([{ ...role, tenant_id: null }], { pagination })
    await expect(listTenantRoles({ page: 1, page_size: 20, sort: '-created_at' })).rejects.toThrow(
      '租户角色服务响应格式异常',
    )

    respond([role], { pagination: { ...pagination, page_size: 101 } })
    await expect(listTenantRoles({ page: 1, page_size: 20, sort: '-created_at' })).rejects.toThrow(
      '租户角色服务响应格式异常',
    )
  })

  it('分页遍历租户权限目录、去重并拒绝平台或停用权限', async () => {
    const adapter = respondSequence([
      {
        data: [permission],
        extra: {
          pagination: { page: 1, page_size: 100, total: 2, total_pages: 2, has_next: true },
        },
      },
      {
        data: [permission, permissionCreate],
        extra: {
          pagination: { page: 2, page_size: 100, total: 2, total_pages: 2, has_next: false },
        },
      },
    ])
    await expect(listTenantPermissions()).resolves.toEqual([permission, permissionCreate])
    expect(adapter).toHaveBeenCalledTimes(2)
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/tenant/permissions',
      params: { page: 1, page_size: 100, sort: 'resource_code,action,code' },
    })
    expect(adapter.mock.calls[0]![0].params).not.toHaveProperty('scope')
    expect(adapter.mock.calls[0]![0].params).not.toHaveProperty('status')

    respond([{ ...permission, scope: 'platform' }], {
      pagination: { page: 1, page_size: 100, total: 1, total_pages: 1, has_next: false },
    })
    await expect(listTenantPermissions()).rejects.toThrow('租户权限服务响应格式异常')

    respond([{ ...permission, status: 'disabled' }], {
      pagination: { page: 1, page_size: 100, total: 1, total_pages: 1, has_next: false },
    })
    await expect(listTenantPermissions()).rejects.toThrow('租户权限服务响应格式异常')
  })

  it('创建、更新、删除租户角色时使用租户路径与规范化数据', async () => {
    const adapter = respond(role)
    await expect(
      createTenantRole({
        code: ' Tenant.Operator ',
        name: ' 租户运营员 ',
        description: ' 管理当前租户日常运营 ',
        permissionCodes: ['iam:role:read'],
      }),
    ).resolves.toEqual(role)
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'post',
      url: '/api/v1/tenant/roles',
    })
    expect(adapter.mock.calls[0]![0].params).toBeUndefined()
    expect(JSON.parse(adapter.mock.calls[0]![0].data)).toEqual({
      code: 'tenant.operator',
      name: '租户运营员',
      description: '管理当前租户日常运营',
    })

    await getTenantRole(role.id)
    expect(adapter.mock.calls[1]![0]).toMatchObject({
      method: 'get',
      url: `/api/v1/tenant/roles/${role.id}`,
    })

    await updateTenantRole(role.id, {
      name: ' 租户运营 ',
      description: '   ',
      version: 2,
    })
    expect(adapter.mock.calls[2]![0]).toMatchObject({
      method: 'patch',
      url: `/api/v1/tenant/roles/${role.id}`,
    })
    expect(JSON.parse(adapter.mock.calls[2]![0].data)).toEqual({
      name: '租户运营',
      description: null,
      version: 2,
    })

    await updateTenantRole(role.id, { status: 'disabled', version: 3 })
    expect(JSON.parse(adapter.mock.calls[3]![0].data)).toEqual({
      status: 'disabled',
      version: 3,
    })

    adapter.mockResolvedValueOnce(makeResponse(adapter.mock.calls[0]![0], null))
    await expect(deleteTenantRole(role.id, 4)).resolves.toBeUndefined()
    expect(adapter.mock.calls[4]![0]).toMatchObject({
      method: 'delete',
      url: `/api/v1/tenant/roles/${role.id}`,
      params: { version: 4 },
    })
  })

  it('查询、批量授予与撤销租户角色权限', async () => {
    const adapter = respond([permission])
    await expect(listTenantRolePermissions(role.id)).resolves.toEqual([permission])
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: `/api/v1/tenant/roles/${role.id}/permissions`,
    })

    await expect(
      grantTenantRolePermissions(role.id, ['iam:role:read', 'iam:role:create', 'iam:role:read']),
    ).resolves.toEqual([permission])
    expect(adapter.mock.calls[1]![0]).toMatchObject({
      method: 'post',
      url: `/api/v1/tenant/roles/${role.id}/permissions`,
    })
    expect(JSON.parse(adapter.mock.calls[1]![0].data)).toEqual({
      permission_codes: ['iam:role:read', 'iam:role:create'],
    })

    adapter.mockResolvedValueOnce(makeResponse(adapter.mock.calls[0]![0], null))
    await expect(revokeTenantRolePermission(role.id, permission.id)).resolves.toBeUndefined()
    expect(adapter.mock.calls[2]![0]).toMatchObject({
      method: 'delete',
      url: `/api/v1/tenant/roles/${role.id}/permissions/${permission.id}`,
    })
    await expect(grantTenantRolePermissions(role.id, [])).rejects.toThrow('请至少选择一个权限')
    await expect(grantTenantRolePermissions(role.id, ['INVALID'])).rejects.toThrow(
      '权限码格式不正确',
    )
  })

  it('租户角色响应拒绝非法 ID 与平台权限绑定响应', async () => {
    await expect(getTenantRole('bad-id')).rejects.toThrow('角色 ID 格式不正确')
    await expect(revokeTenantRolePermission(role.id, 'bad-id')).rejects.toThrow(
      '权限 ID 格式不正确',
    )

    respond([{ ...permission, scope: 'platform' }])
    await expect(listTenantRolePermissions(role.id)).rejects.toThrow('租户权限服务响应格式异常')

    respond('unexpected')
    await expect(deleteTenantRole(role.id, 1)).rejects.toThrow('租户角色服务响应格式异常')
  })

  it('映射租户角色错误与请求 ID', () => {
    expect(tenantRoleErrorMessage({ code: 'ROLE.IN_USE', status: 409 })).toBe(
      '该角色仍被成员分配，无法删除；请先解除相关分配后再试。',
    )
    expect(tenantRoleErrorMessage({ code: 'ROLE.VERSION_CONFLICT', status: 412 })).toBe(
      '该角色已被其他管理员修改，请刷新后重试。',
    )
    expect(
      tenantRoleErrorMessage({ code: 'TENANT.ACCESS_DENIED', status: 403, requestId: 'req-1' }),
    ).toBe('没有执行此操作的权限，请联系租户管理员。（请求 ID：req-1）')
    expect(tenantRoleErrorMessage({ status: 403 })).toBe('没有执行此操作的权限，请联系租户管理员。')
  })
})
