const raw = (import.meta as ImportMeta & { env?: Record<string, string | undefined> }).env?.VITE_NUXIVA_BACKEND;

export const solarBackend: boolean = raw === 'solar';
