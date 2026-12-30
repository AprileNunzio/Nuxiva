import { describe, expect, it } from 'vitest';
import { decodeBase64Url, encodeBase64Url } from './base64url';

describe('base64url', () => {
  it('round trips binary data without padding', () => {
    const bytes = Uint8Array.from([0, 1, 250, 251, 252, 253, 254, 255]);
    const text = encodeBase64Url(bytes.buffer);
    expect(text).not.toMatch(/[+/=]/);
    expect(Array.from(new Uint8Array(decodeBase64Url(text)))).toEqual(Array.from(bytes));
  });

  it('rejects characters outside the alphabet', () => {
    expect(() => decodeBase64Url('ab+/')).toThrow();
    expect(() => decodeBase64Url('a b')).toThrow();
  });
});
