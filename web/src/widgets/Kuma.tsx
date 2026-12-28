import { Tag } from '@uwusuite/design';
import type { Item } from '../board';
import { Row, Settled, WidgetFrame } from './parts';
import { useWidget } from './useWidget';

interface Monitor {
  name: string;
  type: string | null;
  url: string | null;
  /** 1 up, 0 down, 2 pending, 3 maintenance. */
  status: number | null;
  ms: number | null;
  cert_days?: number | null;
}

const STATE = { 0: 'error', 1: 'online', 2: 'connecting', 3: 'offline' } as const;
const ORDER = [0, 2, 3, 1];

export function Kuma({ item, version, href }: { item: Item; version: number; href?: string }) {
  const loaded = useWidget<{ monitors: Monitor[]; up: number; total: number }>(
    item.id,
    30_000,
    version,
  );
  return (
    <WidgetFrame
      title={item.name || 'Uptime Kuma'}
      href={href}
      aside={
        loaded.state === 'ok' && (
          <Tag tone={loaded.data.up === loaded.data.total ? 'success' : 'danger'}>
            {loaded.data.up}/{loaded.data.total} online
          </Tag>
        )
      }
    >
      <Settled loaded={loaded}>
        {({ monitors }) => (
          <div className="dash-scroll -mx-1.5 h-full">
            {[...monitors]
              .sort(
                (a, b) =>
                  ORDER.indexOf(a.status ?? 3) - ORDER.indexOf(b.status ?? 3) ||
                  a.name.localeCompare(b.name),
              )
              .map((monitor) => (
                <Row
                  key={monitor.name}
                  state={STATE[(monitor.status ?? 3) as 0 | 1 | 2 | 3] ?? 'offline'}
                  name={monitor.name}
                  note={
                    monitor.status === 0
                      ? 'offline'
                      : monitor.ms != null
                        ? `${Math.round(monitor.ms)}\u202fms`
                        : undefined
                  }
                  href={monitor.url}
                />
              ))}
          </div>
        )}
      </Settled>
    </WidgetFrame>
  );
}
