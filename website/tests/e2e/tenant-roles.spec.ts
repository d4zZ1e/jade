import type { Page, Route } from '@playwright/test'
import { test, expect } from './fixtures'
import { navigateTo } from './helpers'
import type { Permission, Role } from '../../src/types/role'

const seedTenantSession = async (page: Page) => {
  await page.addInitScript(() => {
    sessionStorage.setItem(
      'jade-scaffold:auth:v1',
      JSON.stringify({
        user: { id: '9007199254740993', name: 'Jade' },
        workspaces: [
          { id: 'platform', scope: 'PLATFORM', name: '平台管理中心' },
          {
            id: 'tenant:1001',
            scope: 'TENANT',
            tenantId: '1001',
            name: '测试租户',
          },
        ],
        defaultWorkspaceId: 'tenant:1001',
        selectedWorkspaceId: 'tenant:1001',
        accessToken: 'e2e-access',
        refreshToken: 'e2e-refresh',
        accessExpiresAt: Date.now() + 86400000,
        refreshExpiresAt: Date.now() + 1296000000,
        permissions: {
          'tenant:1001': [
            'iam:role:read',
            'iam:role:create',
            'iam:role:update',
            'iam:role:delete',
            'iam:permission:read',
            'iam:permission:grant',
            'iam:permission:revoke',
          ],
        },
      }),
    )
  })
}

const installTenantRoles = async (page: Page) => {
  const permissions: Permission[] = [
    {
      id: '9201',
      resource_id: '9101',
      resource_code: 'iam:role',
      scope: 'tenant',
      action: 'read',
      code: 'iam:role:read',
      status: 'active',
      description: '查看租户角色',
      created_at: '2027-01-01T00:00:00Z',
      updated_at: '2027-01-01T00:00:00Z',
    },
    {
      id: '9202',
      resource_id: '9101',
      resource_code: 'iam:role',
      scope: 'tenant',
      action: 'create',
      code: 'iam:role:create',
      status: 'active',
      description: '创建租户角色',
      created_at: '2027-01-01T00:00:00Z',
      updated_at: '2027-01-01T00:00:00Z',
    },
    {
      id: '9203',
      resource_id: '9102',
      resource_code: 'iam:permission',
      scope: 'tenant',
      action: 'grant',
      code: 'iam:permission:grant',
      status: 'active',
      description: '授予租户权限',
      created_at: '2027-01-01T00:00:00Z',
      updated_at: '2027-01-01T00:00:00Z',
    },
  ]
  const roles: Role[] = [
    {
      id: '3000',
      tenant_id: '1001',
      code: 'tenant_admin',
      name: '租户管理员',
      description: '内置租户管理员',
      status: 'active',
      is_system: true,
      created_at: '2027-01-01T00:00:00Z',
      updated_at: '2027-01-01T00:00:00Z',
      version: 1,
    },
    {
      id: '3001',
      tenant_id: '1001',
      code: 'tenant.operator',
      name: '租户运营员',
      description: '管理当前租户日常运营',
      status: 'active',
      is_system: false,
      created_at: '2027-01-02T00:00:00Z',
      updated_at: '2027-01-01T00:00:00Z',
      version: 3,
    },
    {
      id: '3002',
      tenant_id: '1001',
      code: 'tenant.auditor',
      name: '租户审计员',
      description: '只读审计当前租户',
      status: 'disabled',
      is_system: false,
      created_at: '2027-01-03T00:00:00Z',
      updated_at: '2027-01-01T00:00:00Z',
      version: 2,
    },
  ]
  const state = {
    roles,
    permissions,
    bindings: {
      '3000': permissions.map((item) => item.id),
      '3001': ['9201'],
      '3002': [],
    } as Record<string, string[]>,
    writes: [] as { method: string; body?: Record<string, unknown>; id?: string }[],
    grants: [] as { roleId: string; codes: string[] }[],
    revokes: [] as { roleId: string; permissionId: string }[],
  }
  const reply = (route: Route, data: unknown, extra: Record<string, unknown> = {}) =>
    route.fulfill({
      json: { code: 200, message: 'success', data, request_id: 'tenant-role-request', ...extra },
    })

  await page.route(/\/api\/v1\/tenant\/roles(?:\?.*)?$/, async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    if (request.method() === 'GET') {
      const status = url.searchParams.get('status')
      const items = state.roles.filter((role) => !status || role.status === status)
      const current = Math.max(1, Number(url.searchParams.get('page') || 1))
      const size = Math.max(1, Number(url.searchParams.get('page_size') || 20))
      const total = items.length
      return reply(route, items.slice((current - 1) * size, current * size), {
        pagination: {
          page: current,
          page_size: size,
          total,
          total_pages: Math.ceil(total / size),
          has_next: current * size < total,
        },
      })
    }
    if (request.method() !== 'POST') return route.fulfill({ status: 405, json: {} })
    const body = request.postDataJSON() as Record<string, unknown>
    state.writes.push({ method: 'POST', body })
    if (state.roles.some((role) => role.code === body.code)) {
      return route.fulfill({
        status: 409,
        json: {
          code: 'ROLE.CODE_CONFLICT',
          message: 'conflict',
          data: null,
          request_id: 'tenant-role-request',
        },
      })
    }
    const role: Role = {
      id: '4001',
      tenant_id: '1001',
      code: String(body.code),
      name: String(body.name),
      description: body.description ? String(body.description) : null,
      status: 'active',
      is_system: false,
      created_at: '2027-01-04T00:00:00Z',
      updated_at: '2027-01-04T00:00:00Z',
      version: 1,
    }
    state.roles.push(role)
    state.bindings[role.id] = []
    return reply(route, role)
  })

  await page.route(/\/api\/v1\/tenant\/roles\/[0-9]+(?:\?.*)?$/, async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const id = url.pathname.split('/')[5]!
    const role = state.roles.find((item) => item.id === id)
    if (!role) {
      return route.fulfill({
        status: 404,
        json: {
          code: 'ROLE.NOT_FOUND',
          message: 'not found',
          data: null,
          request_id: 'tenant-role-request',
        },
      })
    }
    if (request.method() === 'GET') return reply(route, role)
    if (request.method() === 'DELETE') {
      state.writes.push({
        method: 'DELETE',
        id,
        body: { version: url.searchParams.get('version') },
      })
      state.roles.splice(state.roles.indexOf(role), 1)
      delete state.bindings[id]
      return reply(route, null)
    }
    if (request.method() !== 'PATCH') return route.fulfill({ status: 405, json: {} })
    const body = request.postDataJSON() as Record<string, unknown>
    state.writes.push({ method: 'PATCH', id, body })
    Object.assign(role, body)
    role.version += 1
    return reply(route, role)
  })

  await page.route(/\/api\/v1\/tenant\/permissions(?:\?.*)?$/, async (route) => {
    const url = new URL(route.request().url())
    const current = Math.max(1, Number(url.searchParams.get('page') || 1))
    const size = Math.max(1, Number(url.searchParams.get('page_size') || 100))
    const total = permissions.length
    return reply(route, permissions, {
      pagination: {
        page: current,
        page_size: size,
        total,
        total_pages: Math.ceil(total / size),
        has_next: current * size < total,
      },
    })
  })

  await page.route(/\/api\/v1\/tenant\/roles\/[0-9]+\/permissions$/, async (route) => {
    const request = route.request()
    const roleId = new URL(request.url()).pathname.split('/')[5]!
    if (request.method() === 'GET') {
      const ids = new Set(state.bindings[roleId] ?? [])
      return reply(
        route,
        permissions.filter((permission) => ids.has(permission.id)),
      )
    }
    if (request.method() !== 'POST') return route.fulfill({ status: 405, json: {} })
    const body = request.postDataJSON() as { permission_codes?: string[] }
    const codes = body.permission_codes ?? []
    const matched = codes.map((code) => permissions.find((item) => item.code === code)!)
    state.grants.push({ roleId, codes })
    state.bindings[roleId] = [
      ...new Set([...(state.bindings[roleId] ?? []), ...matched.map((item) => item.id)]),
    ]
    return reply(route, matched)
  })

  await page.route(/\/api\/v1\/tenant\/roles\/[0-9]+\/permissions\/[0-9]+$/, async (route) => {
    const request = route.request()
    if (request.method() !== 'DELETE') return route.fulfill({ status: 405, json: {} })
    const parts = new URL(request.url()).pathname.split('/')
    const roleId = parts[5]!
    const permissionId = parts[7]!
    state.bindings[roleId] = (state.bindings[roleId] ?? []).filter((id) => id !== permissionId)
    state.revokes.push({ roleId, permissionId })
    return reply(route, null)
  })
  return state
}

test('租户导航进入角色管理，列出全部角色并创建绑定权限', async ({ page }) => {
  await seedTenantSession(page)
  const state = await installTenantRoles(page)
  await page.goto('/workspace')
  await navigateTo(page, '角色管理')
  await expect(page).toHaveURL('/tenant-roles')
  await expect(page).toHaveTitle('角色管理 · Jade Scaffold')
  await expect(page.getByRole('main', { name: '角色管理', exact: true })).toBeVisible()
  await expect(page.getByText('共 3 个角色')).toBeVisible()
  await expect(page.getByRole('row').filter({ hasText: 'tenant.auditor' })).toContainText('已停用')
  await expect(page.getByRole('button', { name: '编辑 tenant_admin', exact: true })).toHaveCount(0)
  await expect(page.getByRole('row').filter({ hasText: 'tenant_admin' })).toContainText(
    '系统角色受保护',
  )

  await page.getByRole('button', { name: '创建角色', exact: true }).click()
  const modal = page.getByRole('dialog', { name: '创建角色', exact: true })
  await modal.getByLabel('角色编码', { exact: true }).fill(' Tenant.Report_Auditor ')
  await modal.getByLabel('角色名称', { exact: true }).fill(' 租户审计员 ')
  await modal.getByLabel('角色描述', { exact: true }).fill(' 审计当前租户配置 ')
  await modal.getByRole('treeitem', { name: '查看 iam:role:read', exact: true }).click()
  await modal.getByRole('treeitem', { name: '授予 iam:permission:grant', exact: true }).click()
  await expect(modal).toContainText('已选择 2 项权限')
  await modal.getByRole('button', { name: '创建角色', exact: true }).click()
  await expect(modal).toBeHidden()
  await expect(page.getByRole('row').filter({ hasText: 'tenant.report_auditor' })).toContainText(
    '已启用',
  )
  await expect(page.getByRole('row').filter({ hasText: 'tenant.report_auditor' })).toBeVisible()
  expect(state.writes[0]).toEqual({
    method: 'POST',
    body: {
      code: 'tenant.report_auditor',
      name: '租户审计员',
      description: '审计当前租户配置',
    },
  })
  expect(state.grants).toEqual([
    { roleId: '4001', codes: ['iam:role:read', 'iam:permission:grant'] },
  ])
})

test('编辑租户角色并只同步权限差异', async ({ page }) => {
  await seedTenantSession(page)
  const state = await installTenantRoles(page)
  await page.goto('/tenant-roles')
  await expect(page.getByText('共 3 个角色')).toBeVisible()
  await page.getByRole('button', { name: '编辑 tenant.operator', exact: true }).click()
  const modal = page.getByRole('dialog', { name: '编辑角色', exact: true })
  await expect(modal).toContainText('已选择 1 项权限')
  await expect(modal).toContainText('租户角色')
  await expect(modal).not.toContainText('平台用户')
  await modal.getByRole('treeitem', { name: '查看 iam:role:read', exact: true }).click()
  await modal.getByRole('treeitem', { name: '授予 iam:permission:grant', exact: true }).click()
  await modal.getByLabel('角色名称', { exact: true }).fill('租户运营')
  await modal.getByRole('button', { name: '保存修改', exact: true }).click()
  await expect(modal).toBeHidden()
  await expect(page.getByRole('status').filter({ hasText: '权限已同步' })).toBeVisible()
  expect(state.writes[0]).toEqual({
    method: 'PATCH',
    id: '3001',
    body: {
      version: 3,
      name: '租户运营',
      description: '管理当前租户日常运营',
    },
  })
  expect(state.grants).toEqual([{ roleId: '3001', codes: ['iam:permission:grant'] }])
  expect(state.revokes).toEqual([{ roleId: '3001', permissionId: '9201' }])
})
