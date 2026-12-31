import { afterEach, describe, expect, it, vi } from 'vitest'
import { AxiosError, AxiosHeaders } from 'axios'
import type { InternalAxiosRequestConfig } from 'axios'
import { httpClient } from '@/api/client'
import {
  createRole,
  deleteRole,
  getRole,
  grantRolePermissions,
  listPlatformPermissions,
  listRolePermissions,
  listRoles,
  revokeRolePermission,
  roleErrorMessage,
  updateRole,
} from '@/api/roles'
import {
  normalizeRoleCode,
  type Permission,
  validateRoleCode,
  validateRoleDescription,
  validateRoleName,
} from '@/types/role'

const role = {
  id: '9223372036854775807',
  tenant_id: null,
  code: 'platform.auditor',
  name: '平台审计员',
  description: '只读审计平台配置',
  status: 'active',
  is_system: false,
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
  version: 3,
}
const pagination = { page: 2, page_size: 20, total: 21, total_pages: 2, has_next: false }
const permission: Permission = {
  id: '9223372036854775001',
  resource_id: '9223372036854775000',
  resource_code: 'platform:role',
  scope: 'platform',
  action: 'read',
  code: 'platform:role:read',
  status: 'active',
  description: '查看平台角色',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
}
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

describe('角色 API 契约', () => {
  it('保留顶层分页与字符串 ID，只发送支持的查询和取消信号', async () => {
    const adapter = respond([role], { pagination })
    const controller = new AbortController()
    await expect(
      listRoles(
        { page: 2, page_size: 20, sort: '-created_at', status: 'active' },
        controller.signal,
      ),
    ).resolves.toEqual({ items: [role], pagination })
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/platform/roles',
      params: { page: 2, page_size: 20, sort: '-created_at', status: 'active' },
      signal: controller.signal,
    })
  })
  it('全部状态时省略 status，空列表仍保留零总数', async () => {
    const empty = { ...pagination, page: 1, total: 0, total_pages: 0 }
    const adapter = respond([], { pagination: empty })
    await expect(listRoles({ page: 1, page_size: 20, sort: '-created_at' })).resolves.toEqual({
      items: [],
      pagination: empty,
    })
    expect(adapter.mock.calls[0]![0].params).not.toHaveProperty('status')
  })
  it('创建规范化编码并省略空描述', async () => {
    const adapter = respond(role)
    await expect(
      createRole({
        code: ' Platform.Auditor ',
        name: ' 平台审计员 ',
        description: ' 只读审计平台配置 ',
        permissionCodes: ['platform:role:read'],
      }),
    ).resolves.toEqual(role)
    expect(adapter.mock.calls[0]![0].method).toBe('post')
    expect(adapter.mock.calls[0]![0].url).toBe('/api/v1/platform/roles')
    expect(JSON.parse(adapter.mock.calls[0]![0].data)).toEqual({
      code: 'platform.auditor',
      name: '平台审计员',
      description: '只读审计平台配置',
    })
    await createRole({ code: 'ops', name: '运维', description: '   ' })
    expect(JSON.parse(adapter.mock.calls[1]![0].data)).toEqual({ code: 'ops', name: '运维' })
  })
  it('权限目录按平台 active 分页加载、去重并透传取消信号', async () => {
    const userRead: Permission = {
      ...permission,
      id: '9223372036854775002',
      resource_id: '9223372036854775003',
      resource_code: 'platform:user',
      code: 'platform:user:read',
      description: '查看平台用户',
    }
    const adapter = respondSequence([
      {
        data: [permission],
        extra: {
          pagination: { page: 1, page_size: 100, total: 2, total_pages: 2, has_next: true },
        },
      },
      {
        data: [permission, userRead],
        extra: {
          pagination: { page: 2, page_size: 100, total: 2, total_pages: 2, has_next: false },
        },
      },
    ])
    const controller = new AbortController()
    await expect(listPlatformPermissions(controller.signal)).resolves.toEqual([
      permission,
      userRead,
    ])
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/platform/permissions',
      params: {
        page: 1,
        page_size: 100,
        sort: 'resource_code,action,code',
        scope: 'platform',
        status: 'active',
      },
      signal: controller.signal,
    })
    expect(adapter.mock.calls[1]![0].params).toMatchObject({ page: 2, page_size: 100 })
  })
  it('权限目录拒绝损坏分页与损坏权限，且不无限翻页', async () => {
    respond([permission], {
      pagination: { page: 1, page_size: 100, total: 1, total_pages: 1, has_next: true },
    })
    await expect(listPlatformPermissions()).rejects.toThrow('响应格式异常')
    respond([permission], {
      pagination: { page: 1, page_size: 100, total: 1, total_pages: 1, has_next: false },
    })
    await expect(listPlatformPermissions()).resolves.toEqual([permission])
    for (const invalid of [
      { ...permission, id: 1 },
      { ...permission, resource_id: '0' },
      { ...permission, scope: 'tenant' },
      { ...permission, scope: 'global' },
      { ...permission, status: 'disabled' },
      { ...permission, code: 'platform:role' },
      { ...permission, description: undefined },
      { ...permission, updated_at: 'bad' },
    ]) {
      respond([invalid], {
        pagination: { page: 1, page_size: 100, total: 1, total_pages: 1, has_next: false },
      })
      await expect(listPlatformPermissions()).rejects.toThrow('权限服务响应格式异常')
    }
  })
  it('向平台角色批量授予权限并校验角色 ID、权限码列表与响应', async () => {
    const adapter = respond([permission])
    const controller = new AbortController()
    await expect(
      grantRolePermissions(role.id, [permission.code, permission.code], controller.signal),
    ).resolves.toEqual([permission])
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'post',
      url: `/api/v1/platform/roles/${role.id}/permissions`,
      signal: controller.signal,
    })
    expect(JSON.parse(adapter.mock.calls[0]![0].data)).toEqual({
      permission_codes: [permission.code],
    })
    await expect(grantRolePermissions(role.id, [])).rejects.toThrow('请至少选择一个权限')
    await expect(grantRolePermissions(role.id, ['bad'])).rejects.toThrow('权限码格式')
    expect(adapter).toHaveBeenCalledTimes(1)
    respond([{ ...permission, code: 1 }])
    await expect(grantRolePermissions(role.id, [permission.code])).rejects.toThrow(
      '权限服务响应格式异常',
    )
  })
  it('查询平台角色已绑定权限并严格校验角色 ID 与响应', async () => {
    const adapter = respond([permission])
    const controller = new AbortController()
    await expect(listRolePermissions(role.id, controller.signal)).resolves.toEqual([permission])
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: `/api/v1/platform/roles/${role.id}/permissions`,
      signal: controller.signal,
    })
    respond({ items: [permission] })
    await expect(listRolePermissions(role.id)).rejects.toThrow('权限服务响应格式异常')
    for (const invalid of [
      { ...permission, scope: 'tenant' },
      { ...permission, status: 'disabled' },
      { ...permission, id: 1 },
    ]) {
      respond([invalid])
      await expect(listRolePermissions(role.id)).rejects.toThrow('权限服务响应格式异常')
    }
  })
  it('撤销单个平台角色权限按权限 ID 发送删除并校验响应', async () => {
    const adapter = respond(null)
    const controller = new AbortController()
    await expect(
      revokeRolePermission(role.id, permission.id, controller.signal),
    ).resolves.toBeUndefined()
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'delete',
      url: `/api/v1/platform/roles/${role.id}/permissions/${permission.id}`,
      signal: controller.signal,
    })
    respond(permission)
    await expect(revokeRolePermission(role.id, permission.id)).rejects.toThrow('响应格式异常')
    for (const permissionId of ['../x', '0', '9223372036854775808']) {
      const extra = respond(null)
      await expect(revokeRolePermission(role.id, permissionId)).rejects.toThrow('权限 ID 格式')
      expect(extra).not.toHaveBeenCalled()
    }
  })
  it('读取最新详情，更新携带版本并区分资料、清空描述与启停', async () => {
    const adapter = respond(role)
    await getRole(role.id)
    await updateRole(role.id, { name: ' 平台审计 ', description: ' 新描述 ', version: 3 })
    await updateRole(role.id, { name: '平台审计', description: null, version: 4 })
    await updateRole(role.id, { name: '平台审计', description: '', version: 4 })
    await updateRole(role.id, { status: 'disabled', version: 5 })
    expect(
      adapter.mock.calls.map(([config]) => [
        config.method,
        config.url,
        config.data && JSON.parse(config.data),
      ]),
    ).toEqual([
      ['get', `/api/v1/platform/roles/${role.id}`, undefined],
      [
        'patch',
        `/api/v1/platform/roles/${role.id}`,
        { version: 3, name: '平台审计', description: '新描述' },
      ],
      [
        'patch',
        `/api/v1/platform/roles/${role.id}`,
        { version: 4, name: '平台审计', description: null },
      ],
      [
        'patch',
        `/api/v1/platform/roles/${role.id}`,
        { version: 4, name: '平台审计', description: null },
      ],
      ['patch', `/api/v1/platform/roles/${role.id}`, { version: 5, status: 'disabled' }],
    ])
  })
  it('删除仅携带版本查询参数并接受 data 为 null', async () => {
    const adapter = respond(null)
    await expect(deleteRole(role.id, 3)).resolves.toBeUndefined()
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'delete',
      url: `/api/v1/platform/roles/${role.id}`,
      params: { version: 3 },
    })
  })
  it('删除返回非空数据视为响应异常', async () => {
    respond({ ...role })
    await expect(deleteRole(role.id, 3)).rejects.toThrow('响应格式异常')
  })
  it.each(['../x', '0', '9223372036854775808'])('非法路径 ID %s 不发送请求', async (id) => {
    const adapter = respond(role)
    await expect(getRole(id)).rejects.toThrow('ID 格式')
    await expect(grantRolePermissions(id, [permission.code])).rejects.toThrow('ID 格式')
    await expect(listRolePermissions(id)).rejects.toThrow('ID 格式')
    await expect(revokeRolePermission(id, permission.id)).rejects.toThrow('ID 格式')
    await expect(updateRole(id, { name: 'x', version: 1 })).rejects.toThrow('ID 格式')
    await expect(deleteRole(id, 1)).rejects.toThrow('ID 格式')
    expect(adapter).not.toHaveBeenCalled()
  })
  it.each([
    undefined,
    null,
    { ...pagination, page_size: 101 },
    { ...pagination, total: -1 },
    { ...pagination, page: 1.5 },
  ])('拒绝缺失或损坏分页 %j', async (value) => {
    respond([role], { pagination: value })
    await expect(listRoles({ page: 1, page_size: 20, sort: '-created_at' })).rejects.toThrow(
      '响应格式异常',
    )
  })
  it.each([
    { ...role, id: 922 },
    { ...role, tenant_id: 1001 },
    { ...role, description: undefined },
    { ...role, status: 'removed' },
    { ...role, is_system: 'false' },
    { ...role, version: 0 },
    { ...role, version: 1.5 },
    { ...role, created_at: 'bad' },
  ])('拒绝损坏角色 %j', async (value) => {
    respond(value)
    await expect(getRole(role.id)).rejects.toThrow('响应格式异常')
  })
  it('接受带租户 ID 的角色响应', async () => {
    const tenantRole = { ...role, tenant_id: '1001' }
    respond(tenantRole)
    await expect(getRole(role.id)).resolves.toEqual(tenantRole)
  })
  it('403 中文错误保留 request ID', async () => {
    respond(null, { code: 'AUTH.PERMISSION_DENIED' }, 403)
    const error = await listRoles({ page: 1, page_size: 20, sort: '-created_at' }).catch(
      (cause: unknown) => cause,
    )
    expect(roleErrorMessage(error)).toContain('没有执行此操作的权限')
    expect(roleErrorMessage(error)).toContain('request-test')
  })
  it.each([
    [{ code: 'ROLE.CODE_CONFLICT', status: 409 }, '编码已存在'],
    [{ code: 'ROLE.SYSTEM_PROTECTED', status: 409 }, '系统角色受保护'],
    [{ code: 'ROLE.IN_USE', status: 409 }, '仍被分配'],
    [{ code: 'ROLE.VERSION_CONFLICT', status: 412 }, '已被其他管理员修改'],
    [{ code: 'PERMISSION.NOT_ASSIGNABLE', status: 422 }, '不可分配'],
    [{ code: 'PERMISSION.NOT_FOUND', status: 404 }, '权限不存在或已失效'],
    [{ code: 'ROLE.NOT_FOUND', status: 404 }, '角色不存在'],
    [{ status: 404 }, '不存在'],
    [{ status: 429 }, '过于频繁'],
    [{ status: 500 }, '暂不可用'],
    [{ status: 422 }, '不符合要求'],
  ])('错误 %j 提供业务提示', (error, text) => {
    expect(roleErrorMessage(error)).toContain(text)
  })
  it('响应格式异常与网络失败给出对应提示', () => {
    expect(roleErrorMessage(new Error('角色服务响应格式异常，请稍后重试。'))).toContain(
      '响应格式异常',
    )
    expect(roleErrorMessage(new Error('无法连接认证服务，请检查网络后重试。'))).toContain(
      '请求未完成',
    )
  })
})

describe('角色表单校验', () => {
  it('仅将 ASCII 大写转换为小写并去除首尾空白', () => {
    expect(normalizeRoleCode(' Platform.Auditor ')).toBe('platform.auditor')
    expect(validateRoleCode(' Platform.Auditor ')).toBe('')
  })
  it.each(['', 'ab', '_role', 'bad name', 'éclair', 'a'.repeat(65)])(
    '拒绝非法角色编码 %s',
    (value) => expect(validateRoleCode(value)).not.toBe(''),
  )
  it('接受 3–64 位合法编码边界', () => {
    expect(validateRoleCode('a'.repeat(64))).toBe('')
    expect(validateRoleCode('aud')).toBe('')
  })
  it('角色名称去除首尾空白后为 1–128 个 Unicode 字符', () => {
    expect(validateRoleName('   ')).not.toBe('')
    expect(validateRoleName(' 平台审计员 ')).toBe('')
    expect(validateRoleName('名'.repeat(128))).toBe('')
    expect(validateRoleName('名'.repeat(129))).not.toBe('')
    expect(validateRoleName('😀'.repeat(128))).toBe('')
  })
  it('角色描述可选并按 Unicode 字符校验 512 个字符', () => {
    expect(validateRoleDescription('')).toBe('')
    expect(validateRoleDescription('  ')).toBe('')
    expect(validateRoleDescription('述'.repeat(512))).toBe('')
    expect(validateRoleDescription('述'.repeat(513))).not.toBe('')
  })
})
