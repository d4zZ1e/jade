export const motionDuration = {
  exit: 0.14,
  page: 0.26,
  swap: 0.2,
} as const

export const motionEasing: {
  standard: [number, number, number, number]
  exit: [number, number, number, number]
} = {
  standard: [0.22, 1, 0.36, 1],
  exit: [0.4, 0, 1, 1],
}

export const motionDistance = { sm: 8 } as const

export const motionScale = { zoom: 0.96, exit: 0.985 } as const
