import type { DemoRecord, DemoScenario } from '@/types/demo-record'
import { waitForDemo } from './delay'

export const loadRecords = async (
  scenario: DemoScenario,
  signal: AbortSignal,
): Promise<DemoRecord[]> => {
  await waitForDemo(signal)
  if (scenario === 'error') throw new Error('本地模拟加载失败。点击重试即可恢复正常数据。')
  if (scenario === 'empty') return []
  return [
    { id: 'JD-001', name: '应用入口示例', status: '已完成', updatedAt: '2026-12-30T01:30:00Z' },
    { id: 'JD-002', name: '交互反馈示例', status: '进行中', updatedAt: '2026-12-30T02:15:00Z' },
    { id: 'JD-003', name: '页面扩展示例', status: '待开始', updatedAt: '2026-12-30T03:00:00Z' },
  ]
}
