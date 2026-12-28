import { Toaster } from '@uwusuite/design';
import { useCallback, useEffect, useState } from 'react';
import { api, type AuthState } from './api';
import { useLook, remembered } from './appearance';
import { SignIn } from './Auth';
import { Dashboard } from './Dashboard';
import { toasts } from './toasts';

export function App() {
  const [auth, setAuth] = useState<AuthState | null>(null);
  const refresh = useCallback(() => {
    api
      .get<AuthState>('/api/auth/state')
      .then(setAuth)
      .catch(() => setAuth({ setup: false, signed_in: false, passkeys: false }));
  }, []);

  useEffect(() => {
    refresh();
    const signedOut = () => setAuth((it) => (it ? { ...it, signed_in: false } : it));
    window.addEventListener('uwudash:signed-out', signedOut);
    return () => window.removeEventListener('uwudash:signed-out', signedOut);
  }, [refresh]);

  return (
    <>
      {auth === null ? (
        <Remembered />
      ) : auth.signed_in ? (
        <Dashboard onSignedOut={refresh} />
      ) : (
        <SignIn state={auth} onSignedIn={refresh} />
      )}
      <Toaster store={toasts} />
    </>
  );
}

/** Until the server answers: the remembered look, nothing else. */
function Remembered() {
  useLook(remembered());
  return null;
}
