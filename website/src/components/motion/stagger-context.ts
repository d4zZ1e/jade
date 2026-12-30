import type { InjectionKey, Ref } from 'vue'
import type { MotionDirection } from '@/theme/motion'

export interface MotionStaggerContext {
  direction: Readonly<Ref<MotionDirection>>
  distance: Readonly<Ref<number>>
  reduced: Readonly<Ref<boolean>>
}

export const motionStaggerKey: InjectionKey<MotionStaggerContext> = Symbol('motion-stagger')
