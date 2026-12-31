export type MotionDirection = 'up' | 'down' | 'left' | 'right' | 'none'

export type MotionOffset = {
  x?: number
  y?: number
}

export const motionDuration = {
  exit: 0.14,
  page: 0.26,
  reveal: 0.32,
  collapse: 0.26,
  swap: 0.2,
} as const

export const motionEasing: {
  standard: [number, number, number, number]
  exit: [number, number, number, number]
} = {
  standard: [0.22, 1, 0.36, 1],
  exit: [0.4, 0, 1, 1],
}

export const motionStagger = {
  gap: 0.07,
  amount: 0.2,
} as const

export const motionDistance = {
  xs: 6,
  sm: 8,
  md: 12,
  lg: 16,
} as const

export const motionScale = {
  zoom: 0.96,
  exit: 0.985,
} as const

export const motionSpring = {
  stiffness: 260,
  damping: 30,
  mass: 0.8,
} as const

export const getMotionOffset = (direction: MotionDirection, distance: number): MotionOffset => {
  switch (direction) {
    case 'up':
      return { y: distance }
    case 'down':
      return { y: -distance }
    case 'left':
      return { x: distance }
    case 'right':
      return { x: -distance }
    default:
      return {}
  }
}
