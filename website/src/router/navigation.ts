import type { RouteComponent, RouteRecordRaw } from 'vue-router'
import type { WorkspaceScope } from '@/types/login'
import type { MessageKey } from '@/i18n'

declare module 'vue-router' {
  interface RouteMeta {
    title?: string
    titleKey?: MessageKey
    layout?: 'auth'
    fullWidth?: boolean
    workspaceScope?: WorkspaceScope
    permission?: string
  }
}

export const DEFAULT_WORKSPACE_PATH = '/tenants'
export const TENANT_WORKSPACE_PATH = '/workspace'
export const TENANT_ROLES_PATH = '/tenant-roles'
export const WORKSPACE_SELECTION_PATH = '/workspaces'
export const FORBIDDEN_PATH = '/forbidden'

export interface NavigationItem {
  path: string
  title: string
  titleKey: MessageKey
  icon: string
  description: string
  descriptionKey: MessageKey
  scope: WorkspaceScope
  permission?: string
}

type LazyView = () => Promise<RouteComponent | { default: RouteComponent }>

export interface WorkspacePage extends NavigationItem {
  name: string
  component: LazyView
}

// 工作空间页面只在此处声明一次：路由记录与主导航均由该清单派生。
// 权限码取自 IAM 平台权限目录；未声明 permission 的页面对当前空间的全部成员可见。
export const workspacePages: readonly WorkspacePage[] = [
  {
    name: 'tenants',
    path: DEFAULT_WORKSPACE_PATH,
    title: '租户管理',
    titleKey: 'nav.tenants',
    icon: 'tenant',
    description: '租户信息与启停管理',
    descriptionKey: 'nav.tenantsDescription',
    scope: 'PLATFORM',
    permission: 'platform:tenant:read',
    component: () => import('@/views/TenantsView.vue'),
  },
  {
    name: 'users',
    path: '/users',
    title: '用户管理',
    titleKey: 'nav.users',
    icon: 'user',
    description: '用户信息与启停管理',
    descriptionKey: 'nav.usersDescription',
    scope: 'PLATFORM',
    permission: 'platform:user:read',
    component: () => import('@/views/UsersView.vue'),
  },
  {
    name: 'roles',
    path: '/roles',
    title: '角色管理',
    titleKey: 'nav.roles',
    icon: 'role',
    description: '平台角色与启停管理',
    descriptionKey: 'nav.rolesDescription',
    scope: 'PLATFORM',
    permission: 'platform:role:read',
    component: () => import('@/views/RolesView.vue'),
  },
  {
    name: 'workspace-overview',
    path: TENANT_WORKSPACE_PATH,
    title: '租户总览',
    titleKey: 'nav.overview',
    icon: 'workspace',
    description: '当前租户信息与关键指标',
    descriptionKey: 'nav.overviewDescription',
    scope: 'TENANT',
    permission: 'iam:overview:read',
    component: () => import('@/views/WorkspaceOverviewView.vue'),
  },
  {
    name: 'members',
    path: '/members',
    title: '成员管理',
    titleKey: 'nav.members',
    icon: 'member',
    description: '当前租户成员与状态管理',
    descriptionKey: 'nav.membersDescription',
    scope: 'TENANT',
    permission: 'iam:member:read',
    component: () => import('@/views/MembersView.vue'),
  },
  {
    name: 'tenant-roles',
    path: TENANT_ROLES_PATH,
    title: '角色管理',
    titleKey: 'nav.tenantRoles',
    icon: 'role',
    description: '当前租户角色与权限管理',
    descriptionKey: 'nav.tenantRolesDescription',
    scope: 'TENANT',
    permission: 'iam:role:read',
    component: () => import('@/views/TenantRolesView.vue'),
  },
]

export const navigation: readonly NavigationItem[] = workspacePages.map(
  ({ path, title, titleKey, icon, description, descriptionKey, scope, permission }) => ({
    path,
    title,
    titleKey,
    icon,
    description,
    descriptionKey,
    scope,
    permission,
  }),
)

export const workspaceRoutes: RouteRecordRaw[] = workspacePages.map((page) => ({
  path: page.path,
  name: page.name,
  component: page.component,
  meta: {
    title: page.title,
    titleKey: page.titleKey,
    fullWidth: true,
    workspaceScope: page.scope,
    permission: page.permission,
  },
}))

// permissions 为当前工作空间下发的权限码集合；未下发（null/undefined）时保持按 scope 展示。
export const navigationFor = (
  scope: WorkspaceScope | null | undefined,
  permissions?: ReadonlySet<string> | null,
): NavigationItem[] =>
  scope
    ? navigation.filter(
        (item) =>
          item.scope === scope &&
          (permissions == null ||
            item.permission === undefined ||
            permissions.has(item.permission)),
      )
    : []

export const workspaceHomePath = (
  scope: WorkspaceScope | null | undefined,
  permissions?: ReadonlySet<string> | null,
): string => {
  const home = navigationFor(scope, permissions)[0]
  if (home) return home.path
  return scope === 'TENANT' ? TENANT_WORKSPACE_PATH : DEFAULT_WORKSPACE_PATH
}
