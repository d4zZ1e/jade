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

export interface AuthTenant {
  id: string
  code: string
  name: string
}

export interface AuthContext {
  user_id: string
  username: string
  display_name: string | null
  is_platform_admin: boolean
  current_tenant_id: string | null
  tenants: AuthTenant[]
}

export interface LoginResponse extends LoginTokens {
  auth_context: AuthContext
}

export const isTenantId = (value: string): boolean =>
  /^[1-9][0-9]{0,18}$/.test(value) && BigInt(value) <= 9223372036854775807n
