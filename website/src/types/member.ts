import type { Pagination } from '@/types/tenant'

export type { Pagination }

export type MemberStatus = 'active' | 'disabled' | 'removed'
export type MemberSort =
  '-created_at' | 'created_at' | '-updated_at' | 'updated_at' | 'status' | '-status' | 'id' | '-id'

export interface Member {
  id: string
  tenant_id: string
  user_id: string
  status: MemberStatus
  created_at: string
  updated_at: string
}

export interface MemberQuery {
  page: number
  page_size: number
  sort: MemberSort
  status?: MemberStatus
}

export interface MemberInput {
  user_id: string
}

export interface MemberUpdate {
  status: MemberStatus
}

export const isMemberId = (value: string): boolean =>
  /^[1-9][0-9]{0,18}$/.test(value) && BigInt(value) <= 9223372036854775807n

export const isMemberUserId = (value: string): boolean =>
  /^[1-9][0-9]{0,18}$/.test(value) && BigInt(value) <= 9223372036854775807n

export const normalizeMemberUserId = (value: string): string => value.trim()

export const validateMemberUserId = (value: string): string =>
  isMemberUserId(normalizeMemberUserId(value))
    ? ''
    : '请输入 1–19 位有效数字的用户 ID（不超过 9223372036854775807）。'
