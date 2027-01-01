import { describe, expect, it } from 'vitest'
import { router } from '@/router'
import {
  DEFAULT_WORKSPACE_PATH,
  FORBIDDEN_PATH,
  TENANT_ROLES_PATH,
  TENANT_WORKSPACE_PATH,
  navigation,
  navigationFor,
  workspaceHomePath,
  workspacePages,
  workspaceRoutes,
} from '@/router/navigation'

describe('主导航按工作空间范围过滤', () => {
  it('平台工作空间按声明顺序展示三个管理入口', () => {
    expect(
      navigationFor('PLATFORM').map((item) => [item.title, item.path, item.permission]),
    ).toEqual([
      ['租户管理', '/tenants', 'platform:tenant:read'],
      ['用户管理', '/users', 'platform:user:read'],
      ['角色管理', '/roles', 'platform:role:read'],
    ])
  })

  it('租户工作空间展示租户总览、成员与角色管理并声明各自权限码', () => {
    expect(navigationFor('TENANT').map((item) => [item.path, item.permission])).toEqual([
      [TENANT_WORKSPACE_PATH, 'iam:overview:read'],
      ['/members', 'iam:member:read'],
      [TENANT_ROLES_PATH, 'iam:role:read'],
    ])
  })

  it('未选择范围或未知范围时没有菜单', () => {
    expect(navigationFor(null)).toEqual([])
    expect(navigationFor(undefined)).toEqual([])
  })

  it('未下发权限码时保持按范围展示全部菜单', () => {
    expect(navigationFor('PLATFORM')).toHaveLength(3)
    expect(navigationFor('PLATFORM', null)).toHaveLength(3)
    expect(navigationFor('TENANT', null)).toHaveLength(3)
  })
})

describe('主导航按权限码过滤', () => {
  it('只展示已授予权限码的页面', () => {
    expect(
      navigationFor('PLATFORM', new Set(['platform:user:read', 'platform:role:read'])).map(
        (item) => item.path,
      ),
    ).toEqual(['/users', '/roles'])
  })

  it('空权限集合隐藏全部受限页面', () => {
    expect(navigationFor('PLATFORM', new Set())).toEqual([])
  })

  it('其他空间或未知权限码不产生菜单', () => {
    expect(
      navigationFor('PLATFORM', new Set(['iam:member:read', 'platform:unknown:read'])),
    ).toEqual([])
  })

  it('租户总览、成员与角色管理均按对应读取权限展示', () => {
    expect(navigationFor('TENANT', new Set())).toEqual([])
    expect(
      navigationFor('TENANT', new Set(['iam:overview:read'])).map((item) => item.path),
    ).toEqual([TENANT_WORKSPACE_PATH])
    expect(navigationFor('TENANT', new Set(['platform:tenant:read']))).toEqual([])
    expect(
      navigationFor(
        'TENANT',
        new Set(['iam:overview:read', 'iam:member:read', 'iam:role:read', 'platform:user:read']),
      ).map((item) => item.path),
    ).toEqual([TENANT_WORKSPACE_PATH, '/members', TENANT_ROLES_PATH])
  })
})

describe('工作空间首页取首个可访问菜单', () => {
  it('未下发权限码时保持既有首页', () => {
    expect(workspaceHomePath('PLATFORM')).toBe(DEFAULT_WORKSPACE_PATH)
    expect(workspaceHomePath('PLATFORM', null)).toBe(DEFAULT_WORKSPACE_PATH)
    expect(workspaceHomePath('TENANT')).toBe(TENANT_WORKSPACE_PATH)
  })

  it('平台工作空间跳过无权限的默认首页', () => {
    expect(workspaceHomePath('PLATFORM', new Set(['platform:user:read']))).toBe('/users')
    expect(workspaceHomePath('PLATFORM', new Set(['platform:role:read']))).toBe('/roles')
  })

  it('没有任何可访问页面时回退默认路径，由守卫转入无访问权限页', () => {
    expect(workspaceHomePath('PLATFORM', new Set())).toBe(DEFAULT_WORKSPACE_PATH)
    expect(workspaceHomePath('TENANT', new Set())).toBe(TENANT_WORKSPACE_PATH)
  })
})

describe('路由记录与主导航同源', () => {
  it('每个导航声明对应同名路由且标题、范围与权限码一致', () => {
    expect(workspaceRoutes).toHaveLength(navigation.length)
    expect(workspacePages).toHaveLength(navigation.length)
    for (const item of navigation) {
      const resolved = router.resolve(item.path)
      expect(resolved.name).toBeTypeOf('string')
      expect(resolved.meta.title).toBe(item.title)
      expect(resolved.meta.workspaceScope).toBe(item.scope)
      expect(resolved.meta.permission).toBe(item.permission)
    }
  })

  it('无访问权限页不声明工作空间范围与权限码', () => {
    const resolved = router.resolve(FORBIDDEN_PATH)
    expect(resolved.name).toBe('forbidden')
    expect(resolved.meta.title).toBe('无访问权限')
    expect(resolved.meta.workspaceScope).toBeUndefined()
    expect(resolved.meta.permission).toBeUndefined()
  })

  it('所有工作空间内容页强制铺满，基础说明页不强制', () => {
    expect(workspaceRoutes.every((record) => record.meta?.fullWidth === true)).toBe(true)
    for (const page of workspacePages) {
      expect(router.resolve(page.path).meta.fullWidth).toBe(true)
    }
    expect(router.resolve(FORBIDDEN_PATH).meta.fullWidth).toBeUndefined()
    expect(router.resolve('/missing').meta.fullWidth).toBeUndefined()
  })
})
