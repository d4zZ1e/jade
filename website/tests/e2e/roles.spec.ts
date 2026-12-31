import type { Page } from '@playwright/test'
import { test, expect } from './fixtures'
import { navigateTo } from './helpers'
import type { Permission, Role } from '../../src/types/role'

const installRoles = async (page: Page, count = 2) => {
  const permissions: Permission[] = [
    {
      id: '9101',
      resource_id: '9001',
      resource_code: 'platform:user',
      scope: 'platform',
      action: 'read',
      code: 'platform:user:read',
      status: 'active',
      description: '查看平台用户',
      created_at: '2026-12-31T00:00:00Z',
      updated_at: '2026-12-31T00:00:00Z',
    },
    {
      id: '9102',
      resource_id: '9001',
      resource_code: 'platform:user',
      scope: 'platform',
      action: 'create',
      code: 'platform:user:create',
      status: 'active',
      description: '创建平台用户',
      created_at: '2026-12-31T00:00:00Z',
      updated_at: '2026-12-31T00:00:00Z',
    },
    {
      id: '9103',
      resource_id: '9002',
      resource_code: 'platform:role',
      scope: 'platform',
      action: 'read',
      code: 'platform:role:read',
      status: 'active',
      description: '查看平台角色',
      created_at: '2026-12-31T00:00:00Z',
      updated_at: '2026-12-31T00:00:00Z',
    },
    {
      id: '9104',
      resource_id: '9002',
      resource_code: 'platform:role',
      scope: 'platform',
      action: 'create',
      code: 'platform:role:create',
      status: 'active',
      description: '创建平台角色',
      created_at: '2026-12-31T00:00:00Z',
      updated_at: '2026-12-31T00:00:00Z',
    },
  ]
  const roles = Array.from({ length: count }, (_, i): Role => {
    const system = i === 0
    return {
      id: String(3001 + i),
      tenant_id: null,
      code: system ? 'platform_admin' : `role-${String(i + 1).padStart(2, '0')}`,
      name: system ? '平台管理员' : `测试角色${String(i + 1).padStart(2, '0')}`,
      description: system ? '内置平台管理员' : i % 2 === 0 ? null : `用于测试的角色${i + 1}`,
      status: system || i % 2 ? 'active' : 'disabled',
      is_system: system,
      created_at: `2026-12-${String(i + 1).padStart(2, '0')}T00:00:00Z`,
      updated_at: '2026-12-31T00:00:00Z',
      version: i + 1,
    }
  })
  const state = {
    roles,
    writes: [] as {
      method: string
      body?: Record<string, unknown>
      id?: string
      version?: string | null
    }[],
    permissions,
    grants: [] as { roleId: string; codes: string[] }[],
    revokes: [] as { roleId: string; permissionId: string }[],
    bindings: Object.fromEntries(
      roles.map((role, index) => [
        role.id,
        index === 0 ? permissions.map((permission) => permission.id) : index === 1 ? ['9101'] : [],
      ]),
    ) as Record<string, string[]>,
    listError: 0,
    detailError: 0,
    patchError: 0,
    deleteCode: '' as '' | 'ROLE.IN_USE',
    permissionListError: 0,
    boundPermissionsError: 0,
    grantError: '' as '' | 'PERMISSION.NOT_ASSIGNABLE',
    revokeError: '' as '' | 'PERMISSION.NOT_FOUND',
  }
  await page.route(/\/api\/v1\/platform\/roles(?:\/[0-9]+)?(?:\?.*)?$/, async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const id = url.pathname.split('/')[5]
    const method = request.method()
    const fail = async (status: number, code: string) =>
      route.fulfill({
        status,
        json: { code, message: 'server detail', data: null, request_id: 'role-test-request' },
      })
    const reply = async (data: unknown, extra: Record<string, unknown> = {}) =>
      route.fulfill({
        json: { code: 200, message: 'success', data, request_id: 'role-test-request', ...extra },
      })
    if (method === 'GET' && !id) {
      if (state.listError) return fail(state.listError, 'AUTH.PERMISSION_DENIED')
      let items = state.roles.filter(
        (item) => !url.searchParams.get('status') || item.status === url.searchParams.get('status'),
      )
      const sort = url.searchParams.get('sort') || 'id'
      const key = sort.replace(/^-/, '') as keyof Role
      items = [...items].sort(
        (a, b) =>
          String(a[key] ?? '').localeCompare(String(b[key] ?? '')) *
          (sort.startsWith('-') ? -1 : 1),
      )
      const current = Number(url.searchParams.get('page') || 1)
      const size = Number(url.searchParams.get('page_size') || 20)
      const total = items.length
      return reply(items.slice((current - 1) * size, current * size), {
        pagination: {
          page: current,
          page_size: size,
          total,
          total_pages: Math.ceil(total / size),
          has_next: current * size < total,
        },
      })
    }
    if (method === 'GET') {
      if (state.detailError) return fail(state.detailError, 'ROLE.NOT_FOUND')
      const role = state.roles.find((item) => item.id === id)
      return role ? reply(role) : fail(404, 'ROLE.NOT_FOUND')
    }
    if (method === 'DELETE') {
      state.writes.push({ method, id, version: url.searchParams.get('version') })
      if (state.deleteCode) return fail(409, state.deleteCode)
      const index = state.roles.findIndex((item) => item.id === id)
      if (index < 0) return fail(404, 'ROLE.NOT_FOUND')
      state.roles.splice(index, 1)
      if (id) delete state.bindings[id]
      return reply(null)
    }
    const body = request.postDataJSON() as Record<string, unknown>
    state.writes.push({ method, body, ...(id ? { id } : {}) })
    if (method === 'POST') {
      if (state.roles.some((item) => item.code === body.code))
        return fail(409, 'ROLE.CODE_CONFLICT')
      const role: Role = {
        id: '9223372036854775807',
        tenant_id: null,
        code: String(body.code),
        name: String(body.name),
        description: body.description ? String(body.description) : null,
        status: 'active',
        is_system: false,
        created_at: '2026-12-31T12:00:00Z',
        updated_at: '2026-12-31T12:00:00Z',
        version: 1,
      }
      state.roles.push(role)
      state.bindings[role.id] = []
      return reply(role)
    }
    if (state.patchError) return fail(state.patchError, 'AUTH.PERMISSION_DENIED')
    const role = state.roles.find((item) => item.id === id)
    if (!role) return fail(404, 'ROLE.NOT_FOUND')
    if (body.version !== role.version) return fail(412, 'ROLE.VERSION_CONFLICT')
    const nextVersion = role.version + 1
    Object.assign(role, body)
    role.version = nextVersion
    return reply(role)
  })
  await page.route(/\/api\/v1\/platform\/permissions(?:\?.*)?$/, async (route) => {
    const request = route.request()
    if (request.method() !== 'GET') return route.fulfill({ status: 405, json: {} })
    if (state.permissionListError)
      return route.fulfill({
        status: state.permissionListError,
        json: {
          code: 'AUTH.PERMISSION_DENIED',
          message: 'server detail',
          data: null,
          request_id: 'role-test-request',
        },
      })
    const url = new URL(request.url())
    const scope = url.searchParams.get('scope')
    const status = url.searchParams.get('status')
    const items = state.permissions.filter(
      (item) => (!scope || item.scope === scope) && (!status || item.status === status),
    )
    const current = Math.max(1, Number(url.searchParams.get('page') || 1))
    const size = Math.max(1, Number(url.searchParams.get('page_size') || 100))
    const total = items.length
    return route.fulfill({
      json: {
        code: 200,
        message: 'success',
        data: items.slice((current - 1) * size, current * size),
        pagination: {
          page: current,
          page_size: size,
          total,
          total_pages: Math.ceil(total / size),
          has_next: current * size < total,
        },
        request_id: 'role-test-request',
      },
    })
  })
  await page.route(/\/api\/v1\/platform\/roles\/[0-9]+\/permissions$/, async (route) => {
    const request = route.request()
    const method = request.method()
    const roleId = new URL(request.url()).pathname.split('/')[5]!
    const fail = (status: number, code: string) =>
      route.fulfill({
        status,
        json: { code, message: 'server detail', data: null, request_id: 'role-test-request' },
      })
    const reply = (data: unknown) =>
      route.fulfill({
        json: { code: 200, message: 'success', data, request_id: 'role-test-request' },
      })
    if (method === 'GET') {
      if (state.boundPermissionsError)
        return fail(state.boundPermissionsError, 'AUTH.PERMISSION_DENIED')
      if (!state.roles.some((role) => role.id === roleId)) return fail(404, 'ROLE.NOT_FOUND')
      const ids = new Set(state.bindings[roleId] ?? [])
      return reply(state.permissions.filter((permission) => ids.has(permission.id)))
    }
    if (method !== 'POST') return route.fulfill({ status: 405, json: {} })
    const body = request.postDataJSON() as { permission_codes?: unknown }
    if (state.grantError) return fail(422, state.grantError)
    if (!state.roles.some((role) => role.id === roleId)) return fail(404, 'ROLE.NOT_FOUND')
    const codes = Array.isArray(body.permission_codes)
      ? body.permission_codes.map((code) => String(code))
      : []
    if (!codes.length) return fail(422, 'PERMISSION.NOT_FOUND')
    const matched = codes.map((code) => state.permissions.find((item) => item.code === code))
    if (matched.some((permission) => !permission)) return fail(422, 'PERMISSION.NOT_FOUND')
    state.grants.push({ roleId, codes })
    state.bindings[roleId] = [
      ...new Set([
        ...(state.bindings[roleId] ?? []),
        ...matched.map((permission) => permission!.id),
      ]),
    ]
    return reply(matched)
  })
  await page.route(/\/api\/v1\/platform\/roles\/[0-9]+\/permissions\/[0-9]+$/, async (route) => {
    const request = route.request()
    if (request.method() !== 'DELETE') return route.fulfill({ status: 405, json: {} })
    const parts = new URL(request.url()).pathname.split('/')
    const roleId = parts[5]!
    const permissionId = parts[7]!
    const fail = (status: number, code: string) =>
      route.fulfill({
        status,
        json: { code, message: 'server detail', data: null, request_id: 'role-test-request' },
      })
    if (state.revokeError) return fail(404, state.revokeError)
    if (!state.permissions.some((permission) => permission.id === permissionId))
      return fail(404, 'PERMISSION.NOT_FOUND')
    state.bindings[roleId] = (state.bindings[roleId] ?? []).filter((id) => id !== permissionId)
    state.revokes.push({ roleId, permissionId })
    return route.fulfill({
      json: { code: 200, message: 'success', data: null, request_id: 'role-test-request' },
    })
  })
  return state
}
const openCreate = async (page: Page) => {
  await page.getByRole('button', { name: '创建角色', exact: true }).click()
  return page.getByRole('dialog', { name: '创建角色', exact: true })
}

test('角色导航、创建、编辑、启停与删除完整闭环', async ({ page, isMobile }) => {
  const state = await installRoles(page)
  await page.goto('/tenants')
  await navigateTo(page, '角色管理')
  await expect(page).toHaveURL('/roles')
  await expect(page).toHaveTitle('角色管理 · Jade Scaffold')
  await expect(page.getByRole('main', { name: '角色管理', exact: true })).toBeVisible()
  await expect(page.getByText('共 2 个角色')).toBeVisible()
  await expect(page.getByRole('main')).toHaveCSS('font-size', '13px')
  if (isMobile) {
    for (const control of [
      page.getByRole('button', { name: '创建角色', exact: true }),
      page.getByRole('button', { name: '编辑 role-02', exact: true }),
      page.getByRole('button', { name: '设置', exact: true }),
    ]) {
      const box = await control.boundingBox()
      expect(box!.height).toBeGreaterThanOrEqual(44)
      expect(box!.width).toBeGreaterThanOrEqual(44)
    }
  }
  await expect(page.getByRole('button', { name: '编辑 platform_admin', exact: true })).toHaveCount(
    0,
  )
  await expect(page.getByRole('row').filter({ hasText: 'platform_admin' })).toContainText(
    '系统角色受保护',
  )
  const modal = await openCreate(page)
  await expect(modal.getByLabel('角色编码', { exact: true })).toBeFocused()
  await modal.getByLabel('角色编码', { exact: true }).fill(' Ops.Auditor ')
  await modal.getByLabel('角色名称', { exact: true }).fill(' 运维审计员 ')
  await modal.getByLabel('角色描述', { exact: true }).fill(' 负责审计平台运维操作 ')
  await modal.getByRole('treeitem', { name: '查看 platform:user:read', exact: true }).click()
  await modal.getByRole('treeitem', { name: '查看 platform:role:read', exact: true }).click()
  await expect(modal).toContainText('已选择 2 项权限')
  await modal.getByRole('button', { name: '创建角色', exact: true }).click()
  await expect(modal).toBeHidden()
  await expect(page.getByRole('status').filter({ hasText: '角色已创建' })).toBeVisible()
  await expect(page.getByRole('cell', { name: '9223372036854775807', exact: true })).toBeVisible()
  expect(state.writes[0]).toEqual({
    method: 'POST',
    body: { code: 'ops.auditor', name: '运维审计员', description: '负责审计平台运维操作' },
  })
  expect(state.grants).toEqual([
    {
      roleId: '9223372036854775807',
      codes: ['platform:user:read', 'platform:role:read'],
    },
  ])
  await page.getByRole('button', { name: '编辑 ops.auditor', exact: true }).click()
  const edit = page.getByRole('dialog', { name: '编辑角色', exact: true })
  await expect(edit.getByLabel('角色编码', { exact: true })).toBeDisabled()
  await expect(edit.getByLabel('角色编码', { exact: true })).toHaveValue('ops.auditor')
  await expect(edit.getByLabel('角色名称', { exact: true })).toBeFocused()
  await expect(
    edit.getByRole('treeitem', { name: '查看 platform:user:read', exact: true }),
  ).toHaveAttribute('aria-checked', 'true')
  await expect(
    edit.getByRole('treeitem', { name: '查看 platform:role:read', exact: true }),
  ).toHaveAttribute('aria-checked', 'true')
  await expect(edit).toContainText('已选择 2 项权限')
  await edit.getByLabel('角色名称', { exact: true }).fill('运维审计（更新）')
  await edit.getByLabel('角色描述', { exact: true }).fill('')
  await edit.getByRole('button', { name: '保存修改', exact: true }).click()
  await expect(edit).toBeHidden()
  await expect(page.getByRole('status').filter({ hasText: '角色信息已更新' })).toBeVisible()
  expect(state.writes[1]).toEqual({
    method: 'PATCH',
    id: '9223372036854775807',
    body: { version: 1, name: '运维审计（更新）', description: null },
  })
  expect(state.grants).toHaveLength(1)
  expect(state.revokes).toHaveLength(0)
  await page.getByRole('button', { name: '停用 ops.auditor', exact: true }).click()
  const stop = page.getByRole('dialog', { name: '停用角色', exact: true })
  await expect(stop).toContainText('运维审计（更新）')
  await expect(stop).toContainText('ops.auditor')
  await stop.getByRole('button', { name: '取消', exact: true }).click()
  await expect(stop).toBeHidden()
  expect(state.writes).toHaveLength(2)
  await page.getByRole('button', { name: '停用 ops.auditor', exact: true }).click()
  await stop.getByRole('button', { name: '确认停用', exact: true }).click()
  await expect(stop).toBeHidden()
  expect(state.writes[2]?.body).toEqual({ status: 'disabled', version: 2 })
  await page.getByRole('button', { name: '启用 ops.auditor', exact: true }).click()
  await page.getByRole('button', { name: '确认启用', exact: true }).click()
  await expect(page.getByRole('button', { name: '停用 ops.auditor', exact: true })).toBeVisible()
  expect(state.writes[3]?.body).toEqual({ status: 'active', version: 3 })
  await page.getByRole('button', { name: '删除 ops.auditor', exact: true }).click()
  const remove = page.getByRole('dialog', { name: '删除角色', exact: true })
  await expect(remove).toContainText('不可恢复')
  await remove.getByRole('button', { name: '取消', exact: true }).click()
  await expect(remove).toBeHidden()
  expect(state.writes).toHaveLength(4)
  await page.getByRole('button', { name: '删除 ops.auditor', exact: true }).click()
  await remove.getByRole('button', { name: '确认删除', exact: true }).click()
  await expect(remove).toBeHidden()
  await expect(page.getByRole('status').filter({ hasText: '角色已删除' })).toBeVisible()
  expect(state.writes[4]).toEqual({ method: 'DELETE', id: '9223372036854775807', version: '4' })
  await expect(page.getByRole('button', { name: '编辑 ops.auditor', exact: true })).toHaveCount(0)
})

test('字段校验、编码冲突保留输入并可修正重试', async ({ page }) => {
  const state = await installRoles(page)
  await page.goto('/roles')
  const modal = await openCreate(page)
  await modal.getByRole('button', { name: '创建角色', exact: true }).click()
  await expect(modal.getByLabel('请修正表单错误')).toBeFocused()
  expect(state.writes).toHaveLength(0)
  await modal.getByLabel('角色编码', { exact: true }).fill('ab')
  await modal.getByLabel('角色名称', { exact: true }).fill('名'.repeat(129))
  await modal.getByLabel('角色描述', { exact: true }).fill('述'.repeat(513))
  await modal.getByRole('button', { name: '创建角色', exact: true }).click()
  await expect(modal.getByLabel('请修正表单错误')).toBeFocused()
  expect(state.writes).toHaveLength(0)
  await modal.getByLabel('角色编码', { exact: true }).fill('role-02')
  await modal.getByLabel('角色名称', { exact: true }).fill('保留这个名称')
  await modal.getByLabel('角色描述', { exact: true }).fill('保留这个描述')
  await modal.getByRole('treeitem', { name: '查看 platform:user:read', exact: true }).click()
  await modal.getByRole('button', { name: '创建角色', exact: true }).click()
  await expect(modal.getByText('该角色编码已存在，请使用其他编码。')).toBeVisible()
  await expect(modal.getByLabel('角色编码', { exact: true })).toBeFocused()
  await expect(modal.getByLabel('角色名称', { exact: true })).toHaveValue('保留这个名称')
  await expect(modal.getByLabel('角色描述', { exact: true })).toHaveValue('保留这个描述')
  await modal.getByLabel('角色编码', { exact: true }).fill('ops.auditor')
  await modal.getByRole('button', { name: '创建角色', exact: true }).click()
  await expect(modal).toBeHidden()
  expect(state.writes).toHaveLength(2)
  expect(state.grants).toEqual([{ roleId: '9223372036854775807', codes: ['platform:user:read'] }])
})

test('创建弹窗权限目录加载失败可重试并展示权限树', async ({ page }) => {
  const state = await installRoles(page)
  state.permissionListError = 403
  await page.goto('/roles')
  const modal = await openCreate(page)
  await expect(modal.getByRole('alert')).toContainText('权限列表加载失败')
  await expect(modal.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(modal.getByRole('button', { name: '创建角色', exact: true })).toBeDisabled()
  state.permissionListError = 0
  await modal.getByRole('button', { name: '重试加载权限', exact: true }).click()
  await expect(modal.getByRole('tree', { name: '可分配权限' })).toBeVisible()
  await expect(
    modal.getByRole('treeitem', { name: '查看 platform:role:read', exact: true }),
  ).toBeVisible()
})

test('权限绑定失败保留弹窗，重试整批提交且不重复创建角色', async ({ page }) => {
  const state = await installRoles(page)
  state.grantError = 'PERMISSION.NOT_ASSIGNABLE'
  await page.goto('/roles')
  const modal = await openCreate(page)
  await modal.getByLabel('角色编码', { exact: true }).fill('ops.auditor')
  await modal.getByLabel('角色名称', { exact: true }).fill('运维审计员')
  await modal.getByRole('treeitem', { name: '查看 platform:user:read', exact: true }).click()
  await modal.getByRole('treeitem', { name: '查看 platform:role:read', exact: true }).click()
  await modal.getByRole('button', { name: '创建角色', exact: true }).click()
  await expect(modal.getByRole('alert')).toContainText('角色已创建，但权限绑定未完成')
  await expect(modal.getByRole('alert')).toContainText('共 2 项')
  await expect(modal.getByRole('alert')).toContainText('不可分配')
  await expect(modal.getByLabel('角色名称', { exact: true })).toBeDisabled()
  expect(state.writes.filter((write) => write.method === 'POST')).toHaveLength(1)
  expect(state.grants).toEqual([])
  state.grantError = ''
  await modal.getByRole('button', { name: '重试绑定权限', exact: true }).click()
  await expect(modal).toBeHidden()
  expect(state.writes.filter((write) => write.method === 'POST')).toHaveLength(1)
  expect(state.grants).toEqual([
    {
      roleId: '9223372036854775807',
      codes: ['platform:user:read', 'platform:role:read'],
    },
  ])
  await expect(
    page.getByRole('status').filter({ hasText: '角色已创建并绑定 2 项权限' }),
  ).toBeVisible()
})

test('编辑弹窗加载已绑定权限并支持增删差异同步', async ({ page }) => {
  const state = await installRoles(page)
  await page.goto('/roles')
  await page.getByRole('button', { name: '编辑 role-02', exact: true }).click()
  const edit = page.getByRole('dialog', { name: '编辑角色', exact: true })
  await expect(edit.getByRole('tree', { name: '可分配权限' })).toBeVisible()
  const userRead = edit.getByRole('treeitem', { name: '查看 platform:user:read', exact: true })
  const roleRead = edit.getByRole('treeitem', { name: '查看 platform:role:read', exact: true })
  await expect(userRead).toHaveAttribute('aria-checked', 'true')
  await expect(roleRead).toHaveAttribute('aria-checked', 'false')
  await expect(edit).toContainText('已选择 1 项权限')
  await userRead.click()
  await roleRead.click()
  await expect(userRead).toHaveAttribute('aria-checked', 'false')
  await expect(roleRead).toHaveAttribute('aria-checked', 'true')
  await expect(edit).toContainText('已选择 1 项权限')
  await edit.getByRole('button', { name: '保存修改', exact: true }).click()
  await expect(edit).toBeHidden()
  expect(state.writes).toEqual([
    {
      method: 'PATCH',
      id: '3002',
      body: { version: 2, name: '测试角色02', description: '用于测试的角色2' },
    },
  ])
  expect(state.grants).toEqual([{ roleId: '3002', codes: ['platform:role:read'] }])
  expect(state.revokes).toEqual([{ roleId: '3002', permissionId: '9101' }])
  await expect(
    page.getByRole('status').filter({ hasText: '角色信息已更新，权限已同步' }),
  ).toBeVisible()
  await page.getByRole('button', { name: '编辑 role-02', exact: true }).click()
  await expect(
    edit.getByRole('treeitem', { name: '查看 platform:role:read', exact: true }),
  ).toHaveAttribute('aria-checked', 'true')
  await expect(
    edit.getByRole('treeitem', { name: '查看 platform:user:read', exact: true }),
  ).toHaveAttribute('aria-checked', 'false')
  await edit.getByRole('button', { name: '取消', exact: true }).click()
  await expect(edit).toBeHidden()
})

test('编辑允许清空全部权限并撤销绑定', async ({ page }) => {
  const state = await installRoles(page)
  await page.goto('/roles')
  await page.getByRole('button', { name: '编辑 role-02', exact: true }).click()
  const edit = page.getByRole('dialog', { name: '编辑角色', exact: true })
  const userRead = edit.getByRole('treeitem', { name: '查看 platform:user:read', exact: true })
  await expect(userRead).toHaveAttribute('aria-checked', 'true')
  await userRead.click()
  await expect(edit).toContainText('已选择 0 项权限')
  await edit.getByRole('button', { name: '保存修改', exact: true }).click()
  await expect(edit).toBeHidden()
  expect(state.grants).toEqual([])
  expect(state.revokes).toEqual([{ roleId: '3002', permissionId: '9101' }])
})

test('编辑已绑定权限加载失败可重试，加载完成前禁用保存', async ({ page }) => {
  const state = await installRoles(page)
  state.boundPermissionsError = 403
  await page.goto('/roles')
  await page.getByRole('button', { name: '编辑 role-02', exact: true }).click()
  const edit = page.getByRole('dialog', { name: '编辑角色', exact: true })
  await expect(edit.getByRole('alert')).toContainText('已绑定权限加载失败')
  await expect(edit.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(edit.getByRole('button', { name: '保存修改', exact: true })).toBeDisabled()
  state.boundPermissionsError = 0
  await edit.getByRole('button', { name: '重试加载权限', exact: true }).click()
  await expect(edit.getByRole('tree', { name: '可分配权限' })).toBeVisible()
  await expect(
    edit.getByRole('treeitem', { name: '查看 platform:user:read', exact: true }),
  ).toHaveAttribute('aria-checked', 'true')
  await expect(edit.getByRole('button', { name: '保存修改', exact: true })).toBeEnabled()
})

test('编辑权限同步部分失败后重试只继续剩余步骤且不重复更新资料', async ({ page }) => {
  const state = await installRoles(page)
  state.revokeError = 'PERMISSION.NOT_FOUND'
  await page.goto('/roles')
  await page.getByRole('button', { name: '编辑 role-02', exact: true }).click()
  const edit = page.getByRole('dialog', { name: '编辑角色', exact: true })
  await edit.getByRole('treeitem', { name: '查看 platform:user:read', exact: true }).click()
  await edit.getByRole('treeitem', { name: '查看 platform:role:read', exact: true }).click()
  await edit.getByRole('button', { name: '保存修改', exact: true }).click()
  await expect(edit.getByRole('alert')).toContainText('角色信息已更新，但权限同步未完成')
  await expect(edit.getByRole('alert')).toContainText('剩余 1 项')
  await expect(edit.getByLabel('角色名称', { exact: true })).toBeDisabled()
  expect(state.writes.filter((write) => write.method === 'PATCH')).toHaveLength(1)
  expect(state.grants).toEqual([{ roleId: '3002', codes: ['platform:role:read'] }])
  expect(state.revokes).toEqual([])
  state.revokeError = ''
  await edit.getByRole('button', { name: '重试同步权限', exact: true }).click()
  await expect(edit).toBeHidden()
  expect(state.writes.filter((write) => write.method === 'PATCH')).toHaveLength(1)
  expect(state.grants).toEqual([{ roleId: '3002', codes: ['platform:role:read'] }])
  expect(state.revokes).toEqual([{ roleId: '3002', permissionId: '9101' }])
  await expect(
    page.getByRole('status').filter({ hasText: '角色信息已更新，权限已同步' }),
  ).toBeVisible()
})

test('编辑权限同步中断后关闭弹窗提示未完成', async ({ page }) => {
  const state = await installRoles(page)
  state.revokeError = 'PERMISSION.NOT_FOUND'
  await page.goto('/roles')
  await page.getByRole('button', { name: '编辑 role-02', exact: true }).click()
  const edit = page.getByRole('dialog', { name: '编辑角色', exact: true })
  await edit.getByRole('treeitem', { name: '查看 platform:user:read', exact: true }).click()
  await edit.getByRole('treeitem', { name: '查看 platform:role:read', exact: true }).click()
  await edit.getByRole('button', { name: '保存修改', exact: true }).click()
  await expect(edit.getByRole('alert')).toContainText('权限同步未完成')
  await edit.getByRole('button', { name: '关闭弹窗', exact: true }).click()
  await expect(edit).toBeHidden()
  await expect(
    page.getByRole('status').filter({ hasText: '角色信息已更新，但权限同步尚未完成' }),
  ).toBeVisible()
})

test('服务端分页、每页数量、状态筛选与筛选内启停', async ({ page }) => {
  const state = await installRoles(page, 23)
  const queries: URL[] = []
  page.on('request', (request) => {
    if (request.method() === 'GET' && /\/platform\/roles\?/.test(request.url()))
      queries.push(new URL(request.url()))
  })
  await page.goto('/roles')
  await expect(page.getByRole('row')).toHaveCount(21)
  await page.getByRole('button', { name: '下一页' }).click()
  await expect(page.getByRole('row')).toHaveCount(4)
  await page.getByRole('combobox', { name: '每页数量' }).click()
  await page.getByRole('option', { name: '10 条 / 页', exact: true }).click()
  await expect(page.getByRole('row')).toHaveCount(11)
  expect(queries.at(-1)?.searchParams.get('page')).toBe('1')
  expect(queries.at(-1)?.searchParams.get('page_size')).toBe('10')
  expect(queries.at(-1)?.searchParams.get('sort')).toBe('-created_at')
  await page.getByRole('radiogroup', { name: '状态' }).getByText('已启用', { exact: true }).click()
  await expect(page.getByText('共 12 个角色')).toBeVisible()
  const stopButton = page.getByRole('button', { name: /^停用 role-/ }).first()
  const code = (await stopButton.getAttribute('aria-label'))!.replace('停用 ', '')
  await stopButton.click()
  await page.getByRole('button', { name: '确认停用' }).click()
  await expect(page.getByText('共 11 个角色')).toBeVisible()
  await expect(page.getByRole('button', { name: `停用 ${code}`, exact: true })).toHaveCount(0)
  expect(state.writes.at(-1)?.body).toEqual({ status: 'disabled', version: expect.any(Number) })
})

test('系统角色只读并保持受保护提示', async ({ page }) => {
  const state = await installRoles(page)
  await page.goto('/roles')
  const systemRow = page.getByRole('row').filter({ hasText: 'platform_admin' })
  await expect(systemRow).toContainText('系统角色')
  await expect(systemRow).toContainText('系统角色受保护')
  await expect(systemRow.getByRole('button')).toHaveCount(0)
  const customRow = page.getByRole('row').filter({ hasText: 'role-02' })
  await expect(customRow.getByRole('button')).toHaveCount(3)
  expect(state.writes).toHaveLength(0)
})

test('列表权限错误、重试与空状态明确区分', async ({ page }) => {
  const state = await installRoles(page, 0)
  state.listError = 403
  await page.goto('/roles')
  await expect(page.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(page.getByText('暂无角色', { exact: true })).toHaveCount(0)
  state.listError = 0
  await page.getByRole('button', { name: '重试', exact: true }).click()
  await expect(page.getByText('暂无角色', { exact: true })).toBeVisible()
  await page.getByRole('radiogroup', { name: '状态' }).getByText('已停用', { exact: true }).click()
  await expect(page.getByText('当前状态下暂无角色')).toBeVisible()
})

test('详情与更新失败保留上下文且可重试', async ({ page }) => {
  const state = await installRoles(page)
  state.detailError = 404
  await page.goto('/roles')
  await page.getByRole('button', { name: '编辑 role-02', exact: true }).click()
  const modal = page.getByRole('dialog', { name: '编辑角色', exact: true })
  await expect(modal.getByRole('alert')).toContainText('不存在或已不可访问')
  state.detailError = 0
  await modal.getByRole('button', { name: '重试详情' }).click()
  await expect(modal.getByLabel('角色名称', { exact: true })).toHaveValue('测试角色02')
  await modal.getByLabel('角色名称', { exact: true }).fill('重试角色')
  state.patchError = 403
  await modal.getByRole('button', { name: '保存修改' }).click()
  await expect(modal.getByRole('alert')).toContainText('没有执行此操作的权限')
  await expect(modal.getByLabel('角色名称', { exact: true })).toHaveValue('重试角色')
  state.patchError = 0
  await modal.getByRole('button', { name: '保存修改' }).click()
  await expect(modal).toBeHidden()
})

test('启停版本冲突刷新列表并同步最新状态与版本，可重试成功', async ({ page }) => {
  const state = await installRoles(page)
  await page.goto('/roles')
  await expect(page.getByRole('button', { name: '停用 role-02', exact: true })).toBeVisible()
  state.roles[1]!.status = 'disabled'
  state.roles[1]!.version = 5
  await page.getByRole('button', { name: '停用 role-02', exact: true }).click()
  const stop = page.getByRole('dialog', { name: '停用角色', exact: true })
  await stop.getByRole('button', { name: '确认停用', exact: true }).click()
  await expect(stop.getByRole('alert')).toContainText('已被其他管理员修改')
  const enabled = page.getByRole('dialog', { name: '启用角色', exact: true })
  await expect(enabled).toContainText('role-02')
  await enabled.getByRole('button', { name: '确认启用', exact: true }).click()
  await expect(enabled).toBeHidden()
  expect(state.writes.at(-1)?.body).toEqual({ status: 'active', version: 5 })
})

test('删除被占用时保留弹窗并提示，解除后可重试删除', async ({ page }) => {
  const state = await installRoles(page)
  state.deleteCode = 'ROLE.IN_USE'
  await page.goto('/roles')
  await page.getByRole('button', { name: '删除 role-02', exact: true }).click()
  const dialog = page.getByRole('dialog', { name: '删除角色', exact: true })
  await dialog.getByRole('button', { name: '确认删除', exact: true }).click()
  await expect(dialog.getByRole('alert')).toContainText('仍被分配')
  await expect(dialog).toBeVisible()
  await expect(page.getByRole('button', { name: '删除 role-02', exact: true })).toBeVisible()
  state.deleteCode = ''
  await dialog.getByRole('button', { name: '确认删除', exact: true }).click()
  await expect(dialog).toBeHidden()
  await expect(page.getByRole('button', { name: '删除 role-02', exact: true })).toHaveCount(0)
})

test('键盘打开关闭弹窗并恢复焦点', async ({ page }) => {
  await installRoles(page)
  await page.goto('/roles')
  const trigger = page.getByRole('button', { name: '创建角色', exact: true })
  await trigger.focus()
  await page.keyboard.press('Enter')
  const modal = page.getByRole('dialog', { name: '创建角色', exact: true })
  await expect(modal.getByLabel('角色编码', { exact: true })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(modal).toBeHidden()
  await expect(trigger).toBeFocused()
})

test('各视口、浅深主题和减少动态效果下保持角色页双卡片布局且无页面溢出', async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== 'desktop', '统一在桌面项目覆盖完整视口矩阵')
  await installRoles(page)
  const runtimeErrors: string[] = []
  page.on('pageerror', (error) => runtimeErrors.push(error.message))
  await page.emulateMedia({ reducedMotion: 'reduce' })
  for (const dark of [false, true]) {
    await page.addInitScript(
      (value) =>
        localStorage.setItem(
          'jade-scaffold:appearance:v1',
          JSON.stringify({ mode: value ? 'dark' : 'light' }),
        ),
      dark,
    )
    await page.goto('/roles')
    await expect(page.locator('html')).toHaveAttribute('data-theme', dark ? 'dark' : 'light')
    for (const viewport of [
      { width: 375, height: 812 },
      { width: 768, height: 900 },
      { width: 1024, height: 900 },
      { width: 1440, height: 1000 },
      { width: 1920, height: 1080 },
      { width: 812, height: 375 },
    ]) {
      await page.setViewportSize(viewport)
      await expect(page.getByRole('main', { name: '角色管理', exact: true })).toBeVisible()
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
        true,
      )
      await expect(page.locator('.role-heading, .page-heading')).toHaveCount(0)
      await expect(page.getByRole('row')).toHaveCount(3)
      await expect(page.getByRole('main')).toHaveCSS('font-size', '13px')
      const layout = await page.evaluate(() => {
        const main = document.querySelector('main')!
        const workspace = document.querySelector('.workspace')!.getBoundingClientRect()
        const mainRect = main.getBoundingClientRect()
        const filter = document
          .getElementById('roles-filter-title')!
          .closest('section')!
          .getBoundingClientRect()
        const list = document
          .getElementById('roles-list-title')!
          .closest('section')!
          .getBoundingClientRect()
        const style = getComputedStyle(main)
        return {
          widthGap: workspace.width - mainRect.width,
          filterInset: filter.left - mainRect.left,
          contentPadding: parseFloat(style.paddingLeft),
          cardGap: list.top - filter.bottom,
          cardWidthGap: filter.width - list.width,
          bottomGap: mainRect.bottom - list.bottom - parseFloat(style.paddingBottom),
          filterHeight: filter.height,
          fontSize: style.fontSize,
          rowHeight: document.querySelector('.role-table tbody tr')!.getBoundingClientRect().height,
          paginationGap:
            document.querySelector('.role-pagination')!.getBoundingClientRect().top -
            document.querySelector('.role-table')!.getBoundingClientRect().bottom,
        }
      })
      expect(layout.widthGap).toBeCloseTo(0, 0)
      expect(layout.filterInset).toBeCloseTo(layout.contentPadding, 0)
      expect(layout.cardGap).toBeCloseTo(12, 0)
      expect(layout.cardWidthGap).toBeCloseTo(0, 0)
      expect(layout.bottomGap).toBeCloseTo(0, 0)
      expect(layout.fontSize).toBe('13px')
      expect(layout.paginationGap).toBeLessThanOrEqual(16)
      if (viewport.width >= 1024) {
        expect(layout.filterHeight).toBeLessThanOrEqual(64)
        expect(layout.rowHeight).toBeLessThanOrEqual(40)
      }
      const modal = await openCreate(page)
      await expect(modal.getByLabel('角色名称', { exact: true })).toBeVisible()
      const box = await modal.boundingBox()
      expect(box!.width).toBeLessThanOrEqual(viewport.width - 24)
      await modal.getByRole('button', { name: '取消', exact: true }).click()
      await expect(modal).toBeHidden()
    }
  }
  // 在 1440px 屏幕上，200% 浏览器缩放等效为 720px 的 CSS 布局视口。
  await page.setViewportSize({ width: 720, height: 500 })
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  const modal = await openCreate(page)
  await expect(modal.getByLabel('角色名称', { exact: true })).toBeVisible()
  await modal.getByRole('button', { name: '取消', exact: true }).click()
  expect(runtimeErrors).toEqual([])
})
