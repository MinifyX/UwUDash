// The server's API: one origin, a session cookie, JSON both ways.

export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  const init: RequestInit = { method, credentials: 'same-origin', headers: {} };
  if (body instanceof FormData) {
    init.body = body;
  } else if (body !== undefined) {
    init.body = JSON.stringify(body);
    init.headers = { 'content-type': 'application/json' };
  }
  const response = await fetch(path, init);
  const text = await response.text();
  const data = text ? (JSON.parse(text) as unknown) : null;
  if (!response.ok) {
    const message =
      data && typeof data === 'object' && 'error' in data
        ? String(data.error)
        : response.statusText;
    if (response.status === 401) window.dispatchEvent(new Event('uwudash:signed-out'));
    throw new ApiError(response.status, message);
  }
  return data as T;
}

export const api = {
  get: <T>(path: string) => call<T>('GET', path),
  post: <T>(path: string, body?: unknown) => call<T>('POST', path, body ?? {}),
  put: <T>(path: string, body: unknown) => call<T>('PUT', path, body),
  delete: <T>(path: string) => call<T>('DELETE', path),
};

export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export interface AuthState {
  setup: boolean;
  signed_in: boolean;
  passkeys: boolean;
}

export interface Integration {
  id: string;
  kind: IntegrationKind;
  name: string;
  url: string;
  insecure_tls: boolean;
  has_secret: boolean;
}

export type IntegrationKind = 'immich' | 'kuma' | 'docker' | 'proxmox' | 'loki' | 'prometheus';

export interface Status {
  up: boolean;
  ms: number;
  code: number | null;
  error: string | null;
  at: number;
}

export interface Passkey {
  id: string;
  name: string;
  created: number;
  used: number | null;
}

export interface ApiToken {
  id: string;
  name: string;
  created: number;
  used: number | null;
}

export type WidgetAnswer<T> = { ok: true; data: T } | { ok: false; error: string };
