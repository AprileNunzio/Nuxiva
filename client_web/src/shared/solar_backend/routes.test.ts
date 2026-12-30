import { describe, expect, it } from 'vitest';
import { authHeaders, rewrite } from './routes';
import { clearSession, loadSession, parseSession, saveSession } from './session';

function memory() {
  const items = new Map<string, string>();
  return {
    getItem: (k: string) => items.get(k) ?? null,
    setItem: (k: string, v: string) => void items.set(k, v),
    removeItem: (k: string) => void items.delete(k),
  };
}

describe('rewrite', () => {
  it('maps legacy session reads to the v1 session', () => {
    expect(rewrite('GET', '/api/auth/me')?.path).toBe('/api/v1/session');
    expect(rewrite('GET', '/api/authz/access')?.path).toBe('/api/v1/session');
    expect(rewrite('GET', '/api/system/identity')?.path).toBe('/api/v1/identity');
  });

  it('handles logout locally and ignores everything else', () => {
    expect(rewrite('POST', '/api/auth/logout')?.local).toBe('logout');
    expect(rewrite('POST', '/api/auth/me')).toBeNull();
    expect(rewrite('GET', '/api/shares')).toBeNull();
  });
});

describe('session', () => {
  const good = { session: 'a'.repeat(32), csrf: 'token-1' };

  it('stores and loads a valid session', () => {
    const store = memory();
    saveSession(good, store);
    expect(loadSession(store)).toEqual(good);
    clearSession(store);
    expect(loadSession(store)).toBeNull();
  });

  it('rejects malformed values', () => {
    expect(parseSession(null)).toBeNull();
    expect(parseSession({ session: 'short', csrf: 'x' })).toBeNull();
    expect(parseSession({ session: 'a'.repeat(32), csrf: '' })).toBeNull();
    expect(parseSession({ session: 'a b'.repeat(16), csrf: 'x' })).toBeNull();
    const store = memory();
    store.setItem('nuxiva.solar.session', '{');
    expect(loadSession(store)).toBeNull();
  });

  it('builds headers only with a session', () => {
    expect(authHeaders(null)).toEqual({});
    expect(authHeaders(good)['X-Session']).toBe(good.session);
  });
});
