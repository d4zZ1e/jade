import { describe, expect, it } from 'vitest'
import { getMotionOffset, motionDuration, motionEasing, motionStagger } from '@/theme/motion'

describe('动效基线 token', () => {
  it.each([
    ['up', { y: 12 }],
    ['down', { y: -12 }],
    ['left', { x: 12 }],
    ['right', { x: -12 }],
    ['none', {}],
  ] as const)('方向 %s 生成对应偏移', (direction, expected) => {
    expect(getMotionOffset(direction, 12)).toEqual(expected)
  })

  it('入场慢于离场，缓动与交错节奏保持统一', () => {
    expect(motionDuration.page).toBeGreaterThan(motionDuration.exit)
    expect(motionDuration.reveal).toBeGreaterThan(motionDuration.swap)
    expect(motionEasing.standard).toHaveLength(4)
    expect(motionStagger.gap).toBeGreaterThan(0)
  })
})
