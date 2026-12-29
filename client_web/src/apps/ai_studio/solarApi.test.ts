import { afterEach, describe, expect, it, vi } from 'vitest';
import { SolarError, solarEnter, solarGrant, submitToSolar } from './solarApi';

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('solarApi', () => {
  it('marks every request and reports the status of a refusal', async () => {
    const fetchMock = vi.fn().mockResolvedValue({ ok: false, status: 403, json: async () => ({}) });
    vi.stubGlobal('fetch', fetchMock);
    await expect(solarEnter()).rejects.toMatchObject({ status: 403 });
    await expect(solarEnter()).rejects.toBeInstanceOf(SolarError);
    const init = fetchMock.mock.calls[0][1] as RequestInit;
    expect((init.headers as Record<string, string>)['X-Nuxiva-Request']).toBe('1');
    expect(init.method).toBe('POST');
  });

  it('encodes the user in the path', async () => {
    const fetchMock = vi.fn().mockResolvedValue({ ok: true, status: 200, json: async () => ({}) });
    vi.stubGlobal('fetch', fetchMock);
    await solarGrant('a b/c');
    expect(fetchMock.mock.calls[0][0]).toBe('/api/ai_studio/solar/accounts/a%20b%2Fc');
  });

  it('posts the token in the body to a named window, never in the address', () => {
    const fields: Array<Record<string, string>> = [];
    const form = {
      method: '',
      action: '',
      target: '',
      appendChild: (child: Record<string, string>) => fields.push(child),
      submit: vi.fn(),
      remove: vi.fn(),
    };
    const opened = { opener: 'x' as unknown };
    const open = vi.fn().mockReturnValue(opened);
    vi.stubGlobal('window', { open });
    vi.stubGlobal('document', {
      createElement: (tag: string) => (tag === 'form' ? form : {}),
      body: { appendChild: vi.fn() },
    });
    submitToSolar({ url: 'https://192.168.86.142:8081/enter', token: 'v1.a.b' });
    expect(open).toHaveBeenCalledWith('', 'nuxiva-solar');
    expect(opened.opener).toBeNull();
    expect([form.method, form.target, form.action]).toEqual(['POST', 'nuxiva-solar', 'https://192.168.86.142:8081/enter']);
    expect(fields).toEqual([{ type: 'hidden', name: 'token', value: 'v1.a.b' }]);
    expect(form.submit).toHaveBeenCalledTimes(1);
  });
});
