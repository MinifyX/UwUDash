import { Tag } from '@uwusuite/design';
import { bytes, duration, percent } from '../format';
import type { Item } from '../board';
import { Meter, Settled, WidgetFrame } from './parts';
import { useWidget } from './useWidget';

interface Host {
  name: string;
  up?: number;
  cpu?: number;
  cpus?: number;
  load?: number;
  mem?: number;
  maxmem?: number;
  disk?: number;
  maxdisk?: number;
  uptime?: number;
}

/** CPU, RAM and the root disk of every host node_exporter reports to Prometheus. */
export function Prometheus({
  item,
  version,
  href,
}: {
  item: Item;
  version: number;
  href?: string;
}) {
  const loaded = useWidget<{ hosts: Host[] }>(item.id, 15_000, version);
  const hosts = loaded.state === 'ok' ? loaded.data.hosts : [];
  const up = hosts.filter((host) => host.up === 1).length;
  return (
    <WidgetFrame
      title={item.name || 'Hosts'}
      href={href}
      aside={
        loaded.state === 'ok' && (
          <Tag tone={up === hosts.length ? 'success' : 'warning'}>
            {up}/{hosts.length} erreichbar
          </Tag>
        )
      }
    >
      <Settled loaded={loaded}>
        {(data) => (
          <div className="dash-scroll flex h-full flex-col gap-3">
            {data.hosts.map((host) => (
              <div key={host.name} className="flex flex-col gap-1.5">
                <div className="flex items-baseline gap-2 text-meta">
                  <span className="font-semibold text-ink">{host.name}</span>
                  <span className="text-muted">
                    {host.up === 1
                      ? `läuft seit ${duration(host.uptime)}${host.load != null ? ` · Last ${host.load.toFixed(2)}` : ''}`
                      : 'nicht erreichbar'}
                  </span>
                </div>
                {host.up === 1 && (
                  <>
                    <Usage
                      label="CPU"
                      value={(host.cpu ?? 0) * 100}
                      note={`${Math.round((host.cpu ?? 0) * 100)}\u202f%${host.cpus ? ` von ${host.cpus}` : ''}`}
                    />
                    <Usage
                      label="RAM"
                      value={percent(host.mem, host.maxmem)}
                      note={`${bytes(host.mem)} / ${bytes(host.maxmem)}`}
                    />
                    <Usage
                      label="Disk"
                      value={percent(host.disk, host.maxdisk)}
                      note={`${bytes(host.disk)} / ${bytes(host.maxdisk)}`}
                    />
                  </>
                )}
              </div>
            ))}
          </div>
        )}
      </Settled>
    </WidgetFrame>
  );
}

function Usage({ label, value, note }: { label: string; value: number; note: string }) {
  return (
    <div className="grid grid-cols-[36px_1fr_auto] items-center gap-2 text-meta">
      <span className="text-muted">{label}</span>
      <Meter value={value} label={label} />
      <span className="text-muted tabular-nums">{note}</span>
    </div>
  );
}
