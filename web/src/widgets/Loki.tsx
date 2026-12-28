import { Tag } from '@uwusuite/design';
import { count } from '../format';
import type { Item } from '../board';
import { Settled, WidgetFrame } from './parts';
import { useWidget } from './useWidget';

interface Service {
  host: string;
  /** Empty: the host itself, e.g. a switch's syslog. */
  name: string;
  total: number;
  buckets: number[];
}

interface Errors {
  services: Service[];
  total: number;
  count: number;
  hours: number;
}

/** Errors and worse per service, from Loki, each with how they spread over the time span. */
export function Loki({ item, version, href }: { item: Item; version: number; href?: string }) {
  const loaded = useWidget<Errors>(item.id, 60_000, version);
  return (
    <WidgetFrame
      title={item.name || 'Fehler'}
      href={href}
      aside={
        loaded.state === 'ok' && (
          <Tag tone={loaded.data.total > 0 ? 'warning' : 'success'}>
            {count(loaded.data.total)} in {span(loaded.data.hours)}
          </Tag>
        )
      }
    >
      <Settled loaded={loaded}>
        {({ services, count: all }) =>
          services.length === 0 ? (
            <div className="grid h-full place-items-center text-meta text-muted">
              Keine Fehler (=^･ω･^=)
            </div>
          ) : (
            <div className="dash-scroll -mx-1.5 flex h-full flex-col">
              {services.map((service) => (
                <ServiceRow
                  key={`${service.host}/${service.name}`}
                  service={service}
                  peak={Math.max(...(services[0]?.buckets ?? []), 1)}
                />
              ))}
              {all > services.length && (
                <div className="px-1.5 pt-1 text-meta text-muted">
                  und {all - services.length} weitere
                </div>
              )}
            </div>
          )
        }
      </Settled>
    </WidgetFrame>
  );
}

function ServiceRow({ service, peak }: { service: Service; peak: number }) {
  const own = Math.max(...service.buckets, 1);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)_auto_auto] items-center gap-2 rounded-lg px-1.5 py-1 text-meta">
      <span className="min-w-0 truncate">
        {service.name ? (
          <>
            <span className="text-ink">{service.name}</span>
            <span className="text-muted"> · {service.host}</span>
          </>
        ) : (
          <span className="text-ink">{service.host || 'unbekannt'}</span>
        )}
      </span>
      <Spark buckets={service.buckets} peak={Math.max(own, peak / 4)} />
      <span className="w-12 text-right text-muted tabular-nums">{count(service.total)}</span>
    </div>
  );
}

/** The buckets as small bars, oldest left. */
function Spark({ buckets, peak }: { buckets: number[]; peak: number }) {
  return (
    <svg
      viewBox={`0 0 ${buckets.length * 3} 16`}
      className="h-4 w-[72px] text-warning-ink"
      aria-hidden="true"
      preserveAspectRatio="none"
    >
      {buckets.map((value, index) => {
        const height = value > 0 ? Math.max(2, (Math.min(value, peak) / peak) * 16) : 0.75;
        return (
          <rect
            key={index}
            x={index * 3}
            y={16 - height}
            width={2}
            height={height}
            rx={0.5}
            fill="currentColor"
            opacity={value > 0 ? 0.85 : 0.2}
          />
        );
      })}
    </svg>
  );
}

function span(hours: number): string {
  if (hours % 24 === 0 && hours > 24) return `${hours / 24}\u202fT`;
  return `${hours}\u202fStd.`;
}
