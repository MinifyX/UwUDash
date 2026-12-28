import { Icon, ICONS, Spinner, StatusDot, type StatusState } from '@uwusuite/design';
import type { ReactNode } from 'react';
import type { Loaded } from './useWidget';

/** The frame every widget shares: a small title line, then its content. */
export function WidgetFrame({
  title,
  aside,
  href,
  children,
}: {
  title: ReactNode;
  aside?: ReactNode;
  href?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex h-full min-h-0 flex-col p-4">
      <div className="mb-2 flex min-w-0 items-center gap-2">
        {href ? (
          <a
            href={href}
            target="_blank"
            rel="noreferrer"
            className="truncate text-caption font-semibold tracking-wide text-muted uppercase hover:text-ink"
          >
            {title}
          </a>
        ) : (
          <span className="truncate text-caption font-semibold tracking-wide text-muted uppercase">
            {title}
          </span>
        )}
        <span className="ml-auto shrink-0">{aside}</span>
      </div>
      <div className="min-h-0 flex-1">{children}</div>
    </div>
  );
}

/** Loading, an error, or the content. */
export function Settled<T>({
  loaded,
  children,
}: {
  loaded: Loaded<T>;
  children: (data: T) => ReactNode;
}) {
  if (loaded.state === 'loading') {
    return (
      <div className="grid h-full place-items-center text-muted">
        <Spinner />
      </div>
    );
  }
  if (loaded.state === 'error') return <Problem>{loaded.error}</Problem>;
  return <>{children(loaded.data)}</>;
}

export function Problem({ children }: { children: ReactNode }) {
  return (
    <div className="flex h-full items-start gap-2 text-meta text-warning-ink">
      <Icon icon={ICONS.warning} size="sm" className="mt-0.5 shrink-0" />
      <span className="line-clamp-4 break-words">{children}</span>
    </div>
  );
}

export function Meter({ value, label }: { value: number; label: string }) {
  const level = value >= 90 ? 'full' : value >= 75 ? 'high' : 'ok';
  return (
    <div
      className="dash-meter"
      data-level={level}
      role="meter"
      aria-label={label}
      aria-valuenow={Math.round(value)}
      aria-valuemin={0}
      aria-valuemax={100}
    >
      <span style={{ width: `${value}%` }} />
    </div>
  );
}

export function Stat({ value, label }: { value: ReactNode; label: ReactNode }) {
  return (
    <div className="min-w-0">
      <div className="truncate text-section font-bold tabular-nums">{value}</div>
      <div className="truncate text-meta text-muted">{label}</div>
    </div>
  );
}

/** A row in a widget's list: dot, name, a quiet note on the right. */
export function Row({
  state,
  name,
  note,
  href,
}: {
  state: StatusState;
  name: ReactNode;
  note?: ReactNode;
  href?: string | null;
}) {
  const body = (
    <>
      <StatusDot state={state} />
      <span className="min-w-0 flex-1 truncate">{name}</span>
      {note && <span className="shrink-0 text-meta text-muted tabular-nums">{note}</span>}
    </>
  );
  const className = 'flex items-center gap-2 rounded-lg px-1.5 py-1 text-meta';
  return href ? (
    <a
      href={href}
      target="_blank"
      rel="noreferrer"
      className={`${className} hover:bg-pink-tint/45`}
    >
      {body}
    </a>
  ) : (
    <div className={className}>{body}</div>
  );
}
