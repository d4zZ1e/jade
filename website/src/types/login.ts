export interface LoginCredentials {
  username: string
  password: string
}

export type LoginField = keyof LoginCredentials

export interface LoginRequest {
  username: string
  password: string
}

export interface AccessTokens {
  token_type: 'Bearer'
  access_token: string
  expires_in: number
}

export interface LoginTokens extends AccessTokens {
  refresh_token: string
  refresh_expires_in: number
}

export interface WorkspaceUser {
  id: string
  name: string
}

export type WorkspaceScope = 'PLATFORM' | 'TENANT'

export interface PlatformWorkspace {
  id: 'platform'
  scope: 'PLATFORM'
  name: string
}

export interface TenantWorkspace {
  id: string
  scope: 'TENANT'
  tenantId: string
  name: string
}

export type Workspace = PlatformWorkspace | TenantWorkspace

export interface WorkspaceContext {
  user: WorkspaceUser
  workspaces: Workspace[]
  defaultWorkspaceId: string | null
  // 当前响应所属工作空间可用的权限码；服务端未下发时省略，前端保持按 scope 展示菜单。
  permissions?: string[]
}

export interface LoginResponse extends LoginTokens, WorkspaceContext {}

export interface WorkspaceSelection {
  workspaceId: string | null
}

export const isTenantId = (value: string): boolean =>
  /^[1-9][0-9]{0,18}$/.test(value) && BigInt(value) <= 9223372036854775807n
