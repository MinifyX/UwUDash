import { Icon } from '@uwusuite/design';
import {
  Cloud,
  CloudDrizzle,
  CloudFog,
  CloudLightning,
  CloudMoon,
  CloudRain,
  CloudSnow,
  CloudSun,
  Moon,
  Sun,
  type LucideIcon,
} from 'lucide-react';
import type { Item } from '../board';
import { Settled } from './parts';
import { useWidget } from './useWidget';

interface Weather {
  current: {
    temperature_2m: number;
    apparent_temperature: number;
    relative_humidity_2m: number;
    weather_code: number;
    is_day: number;
    wind_speed_10m: number;
  };
  daily: {
    time: string[];
    weather_code: number[];
    temperature_2m_max: number[];
    temperature_2m_min: number[];
    precipitation_probability_max: number[];
  };
}

/** WMO weather codes, as Open-Meteo gives them. */
export function describe(code: number, day = true): { label: string; icon: LucideIcon } {
  if (code === 0) return { label: 'Klar', icon: day ? Sun : Moon };
  if (code <= 2) return { label: 'Leicht bewölkt', icon: day ? CloudSun : CloudMoon };
  if (code === 3) return { label: 'Bedeckt', icon: Cloud };
  if (code <= 48) return { label: 'Nebel', icon: CloudFog };
  if (code <= 57) return { label: 'Nieselregen', icon: CloudDrizzle };
  if (code <= 67) return { label: 'Regen', icon: CloudRain };
  if (code <= 77) return { label: 'Schnee', icon: CloudSnow };
  if (code <= 82) return { label: 'Regenschauer', icon: CloudRain };
  if (code <= 86) return { label: 'Schneeschauer', icon: CloudSnow };
  return { label: 'Gewitter', icon: CloudLightning };
}

const round = (value: number | undefined) =>
  typeof value === 'number' ? `${Math.round(value)}°` : '–';

export function WeatherWidget({ item, version }: { item: Item; version: number }) {
  const loaded = useWidget<Weather>(item.id, 10 * 60_000, version);
  const place = typeof item.options.place === 'string' ? item.options.place : item.name;
  const days = item.options.forecast === true ? Math.min(Number(item.options.days) || 5, 7) : 0;
  return (
    <div className="@container flex h-full flex-col p-4">
      <Settled loaded={loaded}>
        {({ current, daily }) => {
          const now = describe(current.weather_code, current.is_day === 1);
          return (
            <>
              <div className="flex min-w-0 items-center gap-3">
                <now.icon className="size-10 shrink-0 text-ink" strokeWidth={1.6} aria-hidden />
                <div className="min-w-0">
                  <div className="text-[32px] leading-none font-extrabold tabular-nums">
                    {round(current.temperature_2m)}
                  </div>
                  <div className="truncate text-meta text-muted">
                    {now.label}
                    {place ? ` · ${place}` : ''}
                  </div>
                </div>
                <div className="ml-auto hidden shrink-0 text-right text-meta text-muted @[260px]:block">
                  <div>
                    {round(daily.temperature_2m_max[0])} / {round(daily.temperature_2m_min[0])}
                  </div>
                  <div>gefühlt {round(current.apparent_temperature)}</div>
                </div>
              </div>
              {days > 0 && (
                <div className="mt-auto flex gap-1 pt-3">
                  {daily.time.slice(1, days + 1).map((date, index) => {
                    const day = describe(daily.weather_code[index + 1] ?? 0);
                    return (
                      <div
                        key={date}
                        className="flex min-w-0 flex-1 flex-col items-center gap-1 text-meta"
                      >
                        <span className="text-muted">
                          {new Date(date).toLocaleDateString('de-DE', { weekday: 'short' })}
                        </span>
                        <Icon icon={day.icon} size="md" label={day.label} />
                        <span className="tabular-nums">
                          {round(daily.temperature_2m_max[index + 1])}
                        </span>
                      </div>
                    );
                  })}
                </div>
              )}
            </>
          );
        }}
      </Settled>
    </div>
  );
}
