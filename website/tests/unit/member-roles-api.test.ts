import { afterEach, describe, expect, it, vi } from 'vitest'
import { AxiosError, AxiosHeaders } from 'axios'
import type { InternalAxiosRequestConfig } from 'axios'
import { httpClient } from '@/api/client'
import {
  assignMemberRole,
  listAssignableTenantRoles,
  listMemberRoles,
  memberRoleErrorMessage,
  unassignMemberRole,
} from '@/api/member-roles'

const role = {
  id: '9223372036854775801',
  tenant_id: '9007199254740994',
  code: 'tenant_operator',
  name: '运营角色',
  description: null,
  status: 'active',
  is_system: false,
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
  version: 1,
}
const systemRole = {
  ...role,
  id: '9223372036854775802',
  code: 'tenant_auditor',
  name: '审计角色',
  is_system: true,
}
const pagination = { page: 1, page_size: 100, total: 2, total_pages: 1, has_next: false }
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
    request_id: 'request-role-test',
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

describe('成员角色 API 契约', () => {
  it('列出成员角色使用可信租户路径并保留取消信号', async () => {
    const adapter = respond([role, systemRole])
    const controller = new AbortController()
    await expect(listMemberRoles('4001', controller.signal)).resolves.toEqual([role, systemRole])
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/tenant/members/4001/roles',
      signal: controller.signal,
    })
  })

  it('成员角色响应拒绝非数组、平台角色与损坏角色', async () => {
    respond({ data: [] })
    await expect(listMemberRoles('4001')).rejects.toThrow('响应格式异常')
    respond([{ ...role, tenant_id: null }])
    await expect(listMemberRoles('4001')).rejects.toThrow('响应格式异常')
    respond([{ ...role, status: 'removed' }])
    await expect(listMemberRoles('4001')).rejects.toThrow('响应格式异常')
  })

  it('非法成员或角色 ID 不发送请求', async () => {
    const adapter = respond([role])
    await expect(listMemberRoles('0')).rejects.toThrow('成员 ID 格式')
    await expect(assignMemberRole('4001', '9223372036854775808')).rejects.toThrow('角色 ID 格式')
    await expect(unassignMemberRole('../x', role.id)).rejects.toThrow('成员 ID 格式')
    expect(adapter).not.toHaveBeenCalled()
  })

  it('分页遍历全部 active 租户角色并去重', async () => {
    const adapter = respondSequence([
      {
        data: [role, systemRole],
        extra: {
          pagination: { page: 1, page_size: 100, total: 3, total_pages: 2, has_next: true },
        },
      },
      {
        data: [{ ...systemRole, id: '9223372036854775803', code: 'tenant_viewer' }, systemRole],
        extra: {
          pagination: { page: 2, page_size: 100, total: 3, total_pages: 2, has_next: false },
        },
      },
    ])
    const controller = new AbortController()
    await expect(listAssignableTenantRoles(controller.signal)).resolves.toEqual([
      role,
      systemRole,
      { ...systemRole, id: '9223372036854775803', code: 'tenant_viewer' },
    ])
    expect(adapter).toHaveBeenCalledTimes(2)
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/tenant/roles',
      params: { page: 1, page_size: 100, sort: 'code', status: 'active' },
      signal: controller.signal,
    })
    expect(adapter.mock.calls[1]![0].params).toEqual({
      page: 2,
      page_size: 100,
      sort: 'code',
      status: 'active',
    })
  })

  it('租户角色目录拒绝非 active、平台角色与损坏分页', async () => {
    respond([{ ...role, status: 'disabled' }], { pagination })
    await expect(listAssignableTenantRoles()).rejects.toThrow('响应格式异常')
    respond([{ ...role, tenant_id: null }], { pagination })
    await expect(listAssignableTenantRoles()).rejects.toThrow('响应格式异常')
    respond([role], { pagination: { ...pagination, page_size: 101 } })
    await expect(listAssignableTenantRoles()).rejects.toThrow('响应格式异常')
    respond([role], { pagination: { ...pagination, has_next: true } })
    await expect(listAssignableTenantRoles()).rejects.toThrow('响应格式异常')
  })

  it('分配与取消分配不发送请求体且要求空成功响应', async () => {
    const adapter = respond(null)
    const controller = new AbortController()
    await expect(assignMemberRole('4001', role.id, controller.signal)).resolves.toBeUndefined()
    await expect(unassignMemberRole('4001', role.id, controller.signal)).resolves.toBeUndefined()
    expect(adapter.mock.calls.map(([config]) => config.method)).toEqual(['put', 'delete'])
    expect(adapter.mock.calls.every(([config]) => config.data === undefined)).toBe(true)
    expect(adapter.mock.calls[0]![0].url).toBe(`/api/v1/tenant/members/4001/roles/${role.id}`)
    respond({ id: role.id })
    await expect(assignMemberRole('4001', role.id)).rejects.toThrow('响应格式异常')
    respond({ id: role.id })
    await expect(unassignMemberRole('4001', role.id)).rejects.toThrow('响应格式异常')
  })

  it.each([
    [{ code: 'ROLE.ASSIGNMENT_TARGET_INVALID', status: 422 }, '仅启用中的成员'],
    [{ code: 'ROLE.NOT_FOUND', status: 404 }, '成员或角色不存在'],
    [{ code: 'TENANT.ACCESS_DENIED', status: 403 }, '无法访问该租户'],
    [{ status: 403 }, '没有执行此操作的权限'],
    [{ status: 404 }, '成员或角色不存在'],
    [{ status: 429 }, '操作过于频繁'],
    [{ status: 400 }, '不符合要求'],
    [{ status: 422 }, '不符合要求'],
    [{ status: 500 }, '暂不可用'],
    [new Error('成员角色服务响应格式异常，请稍后重试。'), '响应格式异常'],
    [new Error('network'), '检查网络'],
  ])('映射成员角色错误 %j', (error, message) => {
    expect(memberRoleErrorMessage(error)).toContain(message)
  })

  it('HTTP 错误保留请求 ID 并映射中文说明', async () => {
    respond(null, { code: 'AUTH.PERMISSION_DENIED', request_id: 'role-request-403' }, 403)
    const error = await listMemberRoles('4001').catch((cause: unknown) => cause)
    const message = memberRoleErrorMessage(error)
    expect(message).toContain('没有执行此操作的权限')
    expect(message).toContain('role-request-403')
  })
})
