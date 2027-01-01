import type { TenantStatus } from './tenant'

export interface TenantOverview {
  tenant_id: string
  code: string
  name: string
  status: TenantStatus
  created_at: string
  updated_at: string
  runtime_seconds: number
  member_count: number
  active_member_count: number
  disabled_member_count: number
  removed_member_count: number
  role_count: number
  active_role_count: number
  disabled_role_count: number
  system_role_count: number
  custom_role_count: number
  available_permission_count: number
  member_role_assignment_count: number
  role_permission_grant_count: number
}
