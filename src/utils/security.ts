function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false
  }
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target.isContentEditable
  )
}

function isBlockedDevtoolsShortcut(event: KeyboardEvent): boolean {
  const key = event.key.toLowerCase()
  if (key === 'f12') {
    return true
  }
  if (event.ctrlKey && !event.altKey) {
    if (event.shiftKey && (key === 'i' || key === 'j' || key === 'c')) {
      return true
    }
    if (!event.shiftKey && key === 'u') {
      return true
    }
  }
  if (event.metaKey && event.altKey && (key === 'i' || key === 'j' || key === 'c')) {
    return true
  }
  return false
}

export function initRuntimeHardening(): void {
  if (!import.meta.env.PROD) {
    return
  }

  window.addEventListener('keydown', (event) => {
    if (isBlockedDevtoolsShortcut(event)) {
      event.preventDefault()
    }
  })

  window.addEventListener('contextmenu', (event) => {
    const selectedText = window.getSelection()?.toString() ?? ''
    if (isEditableTarget(event.target) || selectedText.length > 0) {
      return
    }
    event.preventDefault()
  })
}
