export interface LoginCredentials {
  tenant: string
  username: string
  password: string
}

export type LoginField = keyof LoginCredentials

export interface LoginRequest {
  username: string
  password: string
  tenant_id?: string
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

export const isTenantId = (value: string): boolean =>
  /^[1-9][0-9]{0,18}$/.test(value) && BigInt(value) <= 9223372036854775807n
