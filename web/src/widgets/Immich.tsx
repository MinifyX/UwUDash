import { bytes, count } from '../format';
import type { Item } from '../board';
import { Settled, Stat, WidgetFrame } from './parts';
import { useWidget } from './useWidget';

interface Stats {
  photos: number;
  videos: number;
  usage: number;
  users: number;
}

export function Immich({ item, version, href }: { item: Item; version: number; href?: string }) {
  const loaded = useWidget<Stats>(item.id, 5 * 60_000, version);
  const show = (key: string) => item.options[key] !== false;
  return (
    <WidgetFrame title={item.name || 'Immich'} href={href}>
      <Settled loaded={loaded}>
        {(stats) => (
          <div className="grid grid-cols-[repeat(auto-fit,minmax(72px,1fr))] gap-3">
            {show('photos') && <Stat value={count(stats.photos)} label="Fotos" />}
            {show('videos') && <Stat value={count(stats.videos)} label="Videos" />}
            {show('storage') && <Stat value={bytes(stats.usage)} label="Belegt" />}
            {show('users') && <Stat value={count(stats.users)} label="Nutzer" />}
          </div>
        )}
      </Settled>
    </WidgetFrame>
  );
}
