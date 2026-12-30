import { decodeBase64Url, encodeBase64Url } from './base64url';
import { parseSession, saveSession, type SolarSession } from './session';

export class PasskeyError extends Error {
  constructor(readonly reason: 'unsupported' | 'cancelled' | 'rejected' | 'rate_limited' | 'unreachable') {
    super(reason);
    this.name = 'PasskeyError';
  }
}

interface Descriptor {
  readonly id: string;
  readonly type: PublicKeyCredentialType;
  readonly transports?: AuthenticatorTransport[];
}

interface RequestOptions {
  readonly publicKey: {
    readonly challenge: string;
    readonly rpId?: string;
    readonly timeout?: number;
    readonly userVerification?: UserVerificationRequirement;
    readonly allowCredentials?: readonly Descriptor[];
  };
}

async function post(path: string, body?: unknown): Promise<unknown> {
  let response: Response;
  try {
    response = await fetch(`/api/webauthn/${path}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
      cache: 'no-store',
    });
  } catch {
    throw new PasskeyError('unreachable');
  }
  if (response.status === 429) {
    throw new PasskeyError('rate_limited');
  }
  if (!response.ok) {
    throw new PasskeyError('rejected');
  }
  return response.json();
}

function toRequest(options: RequestOptions['publicKey']): PublicKeyCredentialRequestOptions {
  return {
    ...options,
    challenge: decodeBase64Url(options.challenge),
    allowCredentials: options.allowCredentials?.map((item) => ({ ...item, id: decodeBase64Url(item.id) })),
  };
}

export function passkeySupported(): boolean {
  return typeof window !== 'undefined' && 'PublicKeyCredential' in window && !!navigator.credentials;
}

export async function passkeyLogin(): Promise<SolarSession> {
  if (!passkeySupported()) {
    throw new PasskeyError('unsupported');
  }
  const begin = (await post('login/begin')) as RequestOptions;
  let credential: Credential | null;
  try {
    credential = await navigator.credentials.get({ publicKey: toRequest(begin.publicKey) });
  } catch {
    throw new PasskeyError('cancelled');
  }
  if (!(credential instanceof PublicKeyCredential) || !(credential.response instanceof AuthenticatorAssertionResponse)) {
    throw new PasskeyError('rejected');
  }
  const { response } = credential;
  const finished = parseSession(
    await post('login/finish', {
      id: encodeBase64Url(credential.rawId),
      clientDataJSON: encodeBase64Url(response.clientDataJSON),
      authenticatorData: encodeBase64Url(response.authenticatorData),
      signature: encodeBase64Url(response.signature),
    }),
  );
  if (finished === null) {
    throw new PasskeyError('rejected');
  }
  saveSession(finished);
  return finished;
}
