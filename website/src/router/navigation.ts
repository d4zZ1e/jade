export const DEFAULT_WORKSPACE_PATH = '/tenants'

export const navigation = [
  {
    path: DEFAULT_WORKSPACE_PATH,
    title: '租户管理',
    icon: 'tenant',
    description: '租户信息与启停管理',
  },
  {
    path: '/users',
    title: '用户管理',
    icon: 'user',
    description: '用户信息与启停管理',
  },
  {
    path: '/roles',
    title: '角色管理',
    icon: 'role',
    description: '平台角色与启停管理',
  },
] as const
