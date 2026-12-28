import type { Item } from '../board';
import { Clock } from './Clock';
import { DockerWidget } from './Docker';
import { Immich } from './Immich';
import { Kuma } from './Kuma';
import { Loki } from './Loki';
import { Prometheus } from './Prometheus';
import { ProxmoxWidget } from './Proxmox';
import { Rss } from './Rss';
import { WeatherWidget } from './Weather';

/** Every kind but apps: the content of its tile. `href` is the integration's address. */
export function Widget({ item, version, href }: { item: Item; version: number; href?: string }) {
  switch (item.kind) {
    case 'clock':
      return <Clock item={item} />;
    case 'weather':
      return <WeatherWidget item={item} version={version} />;
    case 'rss':
      return <Rss item={item} version={version} />;
    case 'immich':
      return <Immich item={item} version={version} href={href} />;
    case 'kuma':
      return <Kuma item={item} version={version} href={href} />;
    case 'docker':
      return <DockerWidget item={item} version={version} />;
    case 'proxmox':
      return <ProxmoxWidget item={item} version={version} href={href} />;
    case 'loki':
      return <Loki item={item} version={version} href={link(item) ?? href} />;
    case 'prometheus':
      return <Prometheus item={item} version={version} href={link(item) ?? href} />;
    case 'note':
      return (
        <div className="dash-scroll h-full p-4 text-body whitespace-pre-wrap">
          {item.name && <div className="mb-1 font-semibold">{item.name}</div>}
          {String(item.options.text ?? '')}
        </div>
      );
    default:
      return null;
  }
}

/** The address an item sets for its title, if it is one. */
function link(item: Item): string | undefined {
  const value = item.options.link;
  return typeof value === 'string' && /^https?:\/\//i.test(value) ? value : undefined;
}
