export function isSecureProductionUrl(url: string): boolean {
  return url.toLowerCase().startsWith('https://')
}

export function getApiBaseUrl(): string {
  const configured = import.meta.env.VITE_API_BASE_URL?.trim()

  if (import.meta.env.PROD) {
    if (configured !== undefined && configured.length > 0) {
      if (!isSecureProductionUrl(configured)) {
        throw new Error('生产环境 VITE_API_BASE_URL 必须使用 HTTPS 协议')
      }
      return configured
    }
    return ''
  }

  return configured !== undefined && configured.length > 0
    ? configured
    : 'http://localhost:3000/api'
}
