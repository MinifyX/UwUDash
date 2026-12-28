import { ago } from '../format';
import type { Item } from '../board';
import { Settled, WidgetFrame } from './parts';
import { useWidget } from './useWidget';

interface Entry {
  title: string;
  link: string | null;
  date: string | null;
  summary: string;
  source: string;
}

export function Rss({ item, version }: { item: Item; version: number }) {
  const loaded = useWidget<{ entries: Entry[] }>(item.id, 10 * 60_000, version);
  const summaries = item.options.hide_summary !== true;
  return (
    <WidgetFrame title={item.name || 'Neuigkeiten'}>
      <Settled loaded={loaded}>
        {({ entries }) =>
          entries.length === 0 ? (
            <p className="text-meta text-muted">Noch nichts Neues.</p>
          ) : (
            <ul className="dash-scroll -mx-1.5 flex h-full flex-col gap-0.5">
              {entries.map((entry, index) => (
                <li key={`${entry.link}-${index}`}>
                  <a
                    href={entry.link ?? undefined}
                    target="_blank"
                    rel="noreferrer"
                    className="block rounded-xl px-1.5 py-1.5 hover:bg-pink-tint/45"
                  >
                    <div className="line-clamp-2 text-body font-semibold">{entry.title}</div>
                    <div className="truncate text-meta text-muted">
                      {[entry.source, ago(entry.date)].filter(Boolean).join(' · ')}
                    </div>
                    {summaries && entry.summary && (
                      <div className="mt-0.5 line-clamp-2 text-meta text-muted">
                        {entry.summary}
                      </div>
                    )}
                  </a>
                </li>
              ))}
            </ul>
          )
        }
      </Settled>
    </WidgetFrame>
  );
}
