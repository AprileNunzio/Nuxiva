export interface Rewrite {
  readonly path: string;
  readonly local?: 'logout';
}

const SESSION_PATHS: ReadonlySet<string> = new Set(['/api/auth/me', '/api/authz/access']);

export function rewrite(method: string, pathname: string): Rewrite | null {
  if (method === 'GET' && SESSION_PATHS.has(pathname)) {
    return { path: '/api/v1/session' };
  }
  if (method === 'GET' && pathname === '/api/system/identity') {
    return { path: '/api/v1/identity' };
  }
  if (method === 'POST' && pathname === '/api/auth/logout') {
    return { path: pathname, local: 'logout' };
  }
  return null;
}

export function authHeaders(session: { session: string; csrf: string } | null): Record<string, string> {
  if (session === null) {
    return {};
  }
  return { 'X-Session': session.session, 'X-CSRF-Token': session.csrf };
}
