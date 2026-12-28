import { Button, Field, Hint, Nyu, TextInput, Wordmark, ICONS } from '@uwusuite/design';
import { useEffect, useState, type FormEvent } from 'react';
import { api, errorText, type AuthState } from './api';
import { remembered, useLook, wallpaperStyle } from './appearance';
import * as passkey from './passkey';

/** The first password, with the code from the server's log; or signing in. */
export function SignIn({ state, onSignedIn }: { state: AuthState; onSignedIn: () => void }) {
  const look = remembered();
  useLook(look);
  const wallpaper = wallpaperStyle(look.wallpaper);
  return (
    <main className="grid min-h-dvh place-items-center px-4 py-10">
      {look.look === 'glass' && (
        <div className={`dash-wallpaper ${wallpaper.className}`} style={wallpaper.style} />
      )}
      <div className="dash-tile w-full max-w-[400px] p-8">
        <div className="mb-6 flex flex-col items-center gap-3 text-center">
          <Nyu shell="box" mood={state.setup ? 'sparkle' : 'happy'} size={72} title="" />
          <Wordmark product="Dash" className="text-title" />
        </div>
        {state.setup ? <Setup onDone={onSignedIn} /> : <Login state={state} onDone={onSignedIn} />}
      </div>
    </main>
  );
}

function Setup({ onDone }: { onDone: () => void }) {
  const [code, setCode] = useState('');
  const [password, setPassword] = useState('');
  const [repeat, setRepeat] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (password !== repeat) return setError('Die beiden Passwörter sind nicht gleich.');
    setBusy(true);
    setError('');
    try {
      await api.post('/api/auth/setup', { code: code.trim(), password });
      onDone();
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <p className="text-center text-body text-muted">
        Willkommen! Leg dein Passwort fest. Den Einrichtungscode zeigt der Server beim Start im Log
        (<code className="font-mono">docker logs uwudash</code>).
      </p>
      <Field label="Einrichtungscode">
        {(id) => (
          <TextInput
            id={id}
            value={code}
            onChange={(e) => setCode(e.target.value)}
            autoComplete="one-time-code"
            autoFocus
            required
          />
        )}
      </Field>
      <Field label="Passwort" hint="Mindestens 8 Zeichen.">
        {(id, describedBy) => (
          <TextInput
            id={id}
            aria-describedby={describedBy}
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            autoComplete="new-password"
            minLength={8}
            required
          />
        )}
      </Field>
      <Field label="Passwort wiederholen">
        {(id) => (
          <TextInput
            id={id}
            type="password"
            value={repeat}
            onChange={(e) => setRepeat(e.target.value)}
            autoComplete="new-password"
            required
          />
        )}
      </Field>
      {error && <Hint tone="danger">{error}</Hint>}
      <Button type="submit" variant="primary" size="lg" busy={busy}>
        Einrichten
      </Button>
    </form>
  );
}

function Login({ state, onDone }: { state: AuthState; onDone: () => void }) {
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState<'password' | 'passkey' | null>(null);
  const canPasskey = state.passkeys && passkey.supported();

  async function withPassword(event: FormEvent) {
    event.preventDefault();
    setBusy('password');
    setError('');
    try {
      await api.post('/api/auth/login', { password });
      onDone();
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setBusy(null);
    }
  }

  async function withPasskey() {
    setBusy('passkey');
    setError('');
    try {
      const { key, options } = await api.post<{ key: string; options: Record<string, unknown> }>(
        '/api/auth/passkey/options',
      );
      const credential = await passkey.get(options);
      await api.post('/api/auth/passkey/login', { key, credential });
      onDone();
    } catch (cause) {
      if (!(cause instanceof DOMException && cause.name === 'NotAllowedError')) {
        setError(errorText(cause));
      }
    } finally {
      setBusy(null);
    }
  }

  // With a passkey there, ask for it right away; the password stays as the way back.
  useEffect(() => {
    if (canPasskey) void withPasskey();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="flex flex-col gap-4">
      {canPasskey && (
        <>
          <Button
            variant="primary"
            size="lg"
            icon={ICONS.passkey}
            busy={busy === 'passkey'}
            onClick={withPasskey}
          >
            Mit Passkey anmelden
          </Button>
          <div className="text-center text-meta text-faint">oder</div>
        </>
      )}
      <form onSubmit={withPassword} className="flex flex-col gap-4">
        <Field label="Passwort">
          {(id) => (
            <TextInput
              id={id}
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              autoComplete="current-password"
              autoFocus={!canPasskey}
              required
            />
          )}
        </Field>
        {error && <Hint tone="danger">{error}</Hint>}
        <Button
          type="submit"
          variant={canPasskey ? 'secondary' : 'primary'}
          size="lg"
          busy={busy === 'password'}
        >
          Anmelden
        </Button>
      </form>
    </div>
  );
}
