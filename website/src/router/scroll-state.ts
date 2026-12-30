const workspaceScrollPositions = new Map<string, number>()

const getHistoryPosition = (): number => {
  if (typeof window === 'undefined') return 0
  const position = window.history.state?.position
  return typeof position === 'number' ? position : 0
}

const createScrollKey = (position: number, fullPath: string): string => `${position}:${fullPath}`

export const rememberWorkspaceScroll = (fullPath: string, scrollTop: number): void => {
  if (!Number.isFinite(scrollTop)) return
  workspaceScrollPositions.set(
    createScrollKey(getHistoryPosition(), fullPath),
    Math.max(0, scrollTop),
  )
}

export const prepareWorkspaceScroll = (fullPath: string, restore: boolean): number => {
  const position = getHistoryPosition()
  if (!restore) {
    workspaceScrollPositions.forEach((_scrollTop, key) => {
      const entryPosition = Number(key.slice(0, key.indexOf(':')))
      if (entryPosition >= position) workspaceScrollPositions.delete(key)
    })
    return 0
  }
  return workspaceScrollPositions.get(createScrollKey(position, fullPath)) ?? 0
}
