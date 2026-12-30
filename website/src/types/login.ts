export interface LoginCredentials {
  tenant: string
  username: string
  password: string
}

export type LoginField = keyof LoginCredentials
