// WebAuthn's JSON on the wire: binary fields as base64url, as the server sends and reads them.

function fromB64(text: string): ArrayBuffer {
  const base64 = text.replace(/-/g, '+').replace(/_/g, '/');
  const binary = atob(base64 + '='.repeat((4 - (base64.length % 4)) % 4));
  return Uint8Array.from(binary, (char) => char.charCodeAt(0)).buffer;
}

function toB64(buffer: ArrayBuffer | null): string | null {
  if (!buffer) return null;
  let binary = '';
  for (const byte of new Uint8Array(buffer)) binary += String.fromCharCode(byte);
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

interface Descriptor {
  type: 'public-key';
  id: string;
}

export function supported(): boolean {
  return typeof window !== 'undefined' && 'PublicKeyCredential' in window;
}

export async function create(options: Record<string, unknown>): Promise<unknown> {
  const user = options.user as { id: string; name: string; displayName: string };
  const publicKey = {
    ...options,
    challenge: fromB64(options.challenge as string),
    user: { ...user, id: fromB64(user.id) },
    excludeCredentials: ((options.excludeCredentials as Descriptor[]) ?? []).map((it) => ({
      ...it,
      id: fromB64(it.id),
    })),
  } as PublicKeyCredentialCreationOptions;
  const credential = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential;
  const response = credential.response as AuthenticatorAttestationResponse;
  return {
    id: credential.id,
    rawId: toB64(credential.rawId),
    type: credential.type,
    response: {
      attestationObject: toB64(response.attestationObject),
      clientDataJSON: toB64(response.clientDataJSON),
    },
  };
}

export async function get(options: Record<string, unknown>): Promise<unknown> {
  const publicKey = {
    ...options,
    challenge: fromB64(options.challenge as string),
    allowCredentials: ((options.allowCredentials as Descriptor[]) ?? []).map((it) => ({
      ...it,
      id: fromB64(it.id),
    })),
  } as PublicKeyCredentialRequestOptions;
  const credential = (await navigator.credentials.get({ publicKey })) as PublicKeyCredential;
  const response = credential.response as AuthenticatorAssertionResponse;
  return {
    id: credential.id,
    rawId: toB64(credential.rawId),
    type: credential.type,
    response: {
      authenticatorData: toB64(response.authenticatorData),
      clientDataJSON: toB64(response.clientDataJSON),
      signature: toB64(response.signature),
      userHandle: toB64(response.userHandle),
    },
  };
}
