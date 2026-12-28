import { Tag } from '@uwusuite/design';
import { bytes, duration, percent } from '../format';
import type { Item } from '../board';
import { Meter, Row, Settled, WidgetFrame } from './parts';
import { useWidget } from './useWidget';

interface Node {
  name: string;
  status: string;
  cpu: number;
  cpus: number;
  mem: number;
  maxmem: number;
  disk: number;
  maxdisk: number;
  uptime: number;
}

interface Guest {
  id: number;
  name: string;
  type: 'qemu' | 'lxc';
  status: string;
  node: string;
  cpu: number;
  mem: number;
  maxmem: number;
}

interface Proxmox {
  nodes: Node[];
  guests: Guest[];
  running: number;
  storage: { name: string; node: string; disk: number; maxdisk: number }[];
}

export function ProxmoxWidget({
  item,
  version,
  href,
}: {
  item: Item;
  version: number;
  href?: string;
}) {
  const loaded = useWidget<Proxmox>(item.id, 15_000, version);
  return (
    <WidgetFrame
      title={item.name || 'Proxmox'}
      href={href}
      aside={
        loaded.state === 'ok' && (
          <Tag>
            {loaded.data.running}/{loaded.data.guests.length} laufen
          </Tag>
        )
      }
    >
      <Settled loaded={loaded}>
        {({ nodes, guests }) => (
          <div className="dash-scroll flex h-full flex-col gap-3">
            {nodes.map((node) => (
              <div key={node.name} className="flex flex-col gap-1.5">
                <div className="flex items-baseline gap-2 text-meta">
                  <span className="font-semibold text-ink">{node.name}</span>
                  <span className="text-muted">
                    {node.status === 'online' ? `läuft seit ${duration(node.uptime)}` : 'offline'}
                  </span>
                </div>
                <Usage
                  label="CPU"
                  value={node.cpu * 100}
                  note={`${Math.round(node.cpu * 100)}\u202f% von ${node.cpus}`}
                />
                <Usage
                  label="RAM"
                  value={percent(node.mem, node.maxmem)}
                  note={`${bytes(node.mem)} / ${bytes(node.maxmem)}`}
                />
                <Usage
                  label="Disk"
                  value={percent(node.disk, node.maxdisk)}
                  note={`${bytes(node.disk)} / ${bytes(node.maxdisk)}`}
                />
              </div>
            ))}
            {item.h > 1 && guests.length > 0 && (
              <div className="-mx-1.5">
                {guests.map((guest) => (
                  <Row
                    key={`${guest.node}-${guest.id}`}
                    state={guest.status === 'running' ? 'online' : 'offline'}
                    name={`${guest.id} · ${guest.name}`}
                    note={
                      guest.status === 'running'
                        ? `${Math.round(guest.cpu * 100)}\u202f% · ${bytes(guest.mem)}`
                        : guest.type === 'lxc'
                          ? 'CT'
                          : 'VM'
                    }
                  />
                ))}
              </div>
            )}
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
