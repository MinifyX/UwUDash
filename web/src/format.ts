// Numbers as people read them, in German.

const number = new Intl.NumberFormat('de-DE');

export function count(value: unknown): string {
  return typeof value === 'number' ? number.format(value) : '–';
}

export function bytes(value: unknown): string {
  if (typeof value !== 'number' || !Number.isFinite(value)) return '–';
  const units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB'];
  let size = value;
  let unit = 0;
  while (size >= 1000 && unit < units.length - 1) {
    size /= 1000;
    unit += 1;
  }
  const digits = size >= 100 || unit === 0 ? 0 : 1;
  return `${size.toLocaleString('de-DE', { maximumFractionDigits: digits })}\u202f${units[unit]}`;
}

export function percent(part: unknown, whole: unknown): number {
  if (typeof part !== 'number' || typeof whole !== 'number' || whole <= 0) return 0;
  return Math.max(0, Math.min(100, (part / whole) * 100));
}

export function duration(seconds: unknown): string {
  if (typeof seconds !== 'number' || seconds <= 0) return '–';
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  if (days > 0) return `${days}\u202fT ${hours}\u202fStd.`;
  const minutes = Math.floor((seconds % 3600) / 60);
  return hours > 0 ? `${hours}\u202fStd. ${minutes}\u202fMin.` : `${minutes}\u202fMin.`;
}

/** "vor 5 Min." and the like. */
export function ago(date: string | number | null | undefined, now = Date.now()): string {
  if (date == null) return '';
  const then = typeof date === 'number' ? date * 1000 : Date.parse(date);
  if (Number.isNaN(then)) return '';
  const minutes = Math.round((now - then) / 60000);
  if (minutes < 1) return 'gerade eben';
  if (minutes < 60) return `vor ${minutes}\u202fMin.`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `vor ${hours}\u202fStd.`;
  const days = Math.round(hours / 24);
  return days === 1 ? 'gestern' : `vor ${days}\u202fTagen`;
}
