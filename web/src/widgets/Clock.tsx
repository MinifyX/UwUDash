import { useEffect, useState } from 'react';
import type { Item } from '../board';

export function Clock({ item }: { item: Item }) {
  const seconds = item.options.seconds === true;
  const showDate = item.options.date !== false;
  const timeZone =
    typeof item.options.timezone === 'string' && item.options.timezone
      ? item.options.timezone
      : undefined;
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), seconds ? 1000 : 10_000);
    return () => window.clearInterval(timer);
  }, [seconds]);
  const time = now.toLocaleTimeString('de-DE', {
    hour: '2-digit',
    minute: '2-digit',
    second: seconds ? '2-digit' : undefined,
    timeZone,
  });
  const date = now.toLocaleDateString('de-DE', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    timeZone,
  });
  return (
    <div className="flex h-full flex-col justify-center px-5 py-3">
      <div className="text-[clamp(28px,4vw,44px)] leading-none font-extrabold tracking-tight tabular-nums">
        {time}
      </div>
      {showDate && <div className="mt-1.5 truncate text-body text-muted">{date}</div>}
      {item.name && <div className="truncate text-meta text-faint">{item.name}</div>}
    </div>
  );
}
