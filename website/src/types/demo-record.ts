export type DemoScenario = 'normal' | 'empty' | 'error'
export type DemoRecord = {
  id: string
  name: string
  status: '已完成' | '进行中' | '待开始'
  updatedAt: string
}
