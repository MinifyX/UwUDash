import { useEffect, useState } from 'react';
import { api, errorText, type WidgetAnswer } from '../api';

export type Loaded<T> =
  { state: 'loading' } | { state: 'ok'; data: T } | { state: 'error'; error: string };

/** What the server read for a widget, asked again every `every` ms and whenever `version` changes. */
export function useWidget<T>(id: string, every: number, version: number): Loaded<T> {
  const [loaded, setLoaded] = useState<Loaded<T>>({ state: 'loading' });
  useEffect(() => {
    let live = true;
    const load = () =>
      api
        .get<WidgetAnswer<T>>(`/api/widgets/${encodeURIComponent(id)}`)
        .then((answer) => {
          if (!live) return;
          setLoaded(
            answer.ok
              ? { state: 'ok', data: answer.data }
              : { state: 'error', error: answer.error },
          );
        })
        .catch((error) => live && setLoaded({ state: 'error', error: errorText(error) }));
    void load();
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible') void load();
    }, every);
    const visible = () => document.visibilityState === 'visible' && void load();
    document.addEventListener('visibilitychange', visible);
    return () => {
      live = false;
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', visible);
    };
  }, [id, every, version]);
  return loaded;
}
