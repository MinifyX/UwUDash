import { Icon, IconButton, ICONS, StatusDot } from '@uwusuite/design';
import type { Status } from './api';
import { itemTitle, type Item } from './board';
import { Widget } from './widgets';

export const CELL = 100;
export const GAP = 12;

/** An app's picture, or its first letter when there is none (or it fails to load). */
export function AppIcon({ item, size }: { item: Item; size: number }) {
  const letter = (itemTitle(item)[0] ?? '?').toUpperCase();
  return item.icon ? (
    <img
      src={item.icon}
      alt=""
      width={size}
      height={size}
      loading="lazy"
      referrerPolicy="no-referrer"
      className="shrink-0 object-contain"
      style={{ width: size, height: size }}
      onError={(event) => {
        event.currentTarget.style.visibility = 'hidden';
      }}
    />
  ) : (
    <span
      aria-hidden
      className="grid shrink-0 place-items-center rounded-xl bg-pink-tint font-extrabold text-pink-ink"
      style={{ width: size, height: size, fontSize: size * 0.45 }}
    >
      {letter}
    </span>
  );
}

function statusText(status: Status | undefined): {
  state: 'online' | 'error' | 'connecting';
  text: string;
} {
  if (!status) return { state: 'connecting', text: 'Wird geprüft …' };
  if (status.up) return { state: 'online', text: `Erreichbar · ${status.ms}\u202fms` };
  return {
    state: 'error',
    text: status.code
      ? `Antwortet mit ${status.code}`
      : `Nicht erreichbar${status.error ? `: ${status.error}` : ''}`,
  };
}

export function AppTile({ item, status }: { item: Item; status?: Status }) {
  const wide = item.w >= 2;
  const shown = item.ping ? statusText(status) : null;
  return (
    <div
      className={`relative flex h-full min-w-0 ${wide ? 'items-center gap-3 px-4' : 'flex-col items-center justify-center gap-2 px-2'}`}
    >
      <AppIcon item={item} size={wide ? 44 : 40} />
      <div className={`min-w-0 ${wide ? 'flex-1' : 'w-full text-center'}`}>
        <div
          className={`text-body leading-tight font-semibold ${wide ? 'truncate' : 'line-clamp-2 break-words'}`}
        >
          {itemTitle(item)}
        </div>
        {wide && (item.description || shown) && (
          <div className="truncate text-meta text-muted">{item.description || shown?.text}</div>
        )}
      </div>
      {shown && (
        <span className="absolute top-2.5 right-2.5" title={shown.text}>
          <StatusDot state={shown.state} />
          <span className="sr-only">{shown.text}</span>
        </span>
      )}
    </div>
  );
}

/** One tile on the board: a link for apps, a widget for the rest; in edit mode, with its tools. */
export function Tile({
  item,
  span,
  status,
  version,
  editing,
  integrationUrl,
  onEdit,
  onRemove,
  dragging,
  ...rest
}: {
  item: Item;
  span: number;
  status?: Status;
  version: number;
  editing: boolean;
  integrationUrl?: string;
  onEdit: () => void;
  onRemove: () => void;
  dragging?: boolean;
} & React.HTMLAttributes<HTMLElement> & { ref?: React.Ref<HTMLElement> }) {
  const style: React.CSSProperties = {
    gridColumn: `span ${span}`,
    gridRow: `span ${Math.max(1, item.h)}`,
    ...rest.style,
  };
  const content =
    item.kind === 'app' ? (
      <AppTile item={item} status={status} />
    ) : (
      <Widget item={item} version={version} href={integrationUrl} />
    );
  if (editing) {
    return (
      <div
        {...(rest as React.HTMLAttributes<HTMLDivElement>)}
        ref={rest.ref as React.Ref<HTMLDivElement>}
        style={style}
        className={`dash-tile group relative min-w-0 cursor-grab touch-none overflow-hidden select-none ${dragging ? 'z-10 opacity-80 shadow-float' : ''}`}
      >
        <div className="pointer-events-none h-full">{content}</div>
        <div className="absolute top-1.5 right-1.5 flex gap-1 rounded-full bg-surface/90 p-0.5 shadow-float">
          <IconButton
            size="sm"
            icon={ICONS.edit}
            label="Bearbeiten"
            onPointerDown={(e) => e.stopPropagation()}
            onClick={onEdit}
          />
          <IconButton
            size="sm"
            icon={ICONS.delete}
            label="Entfernen"
            onPointerDown={(e) => e.stopPropagation()}
            onClick={onRemove}
          />
        </div>
        <Icon
          icon={ICONS.more}
          size="xs"
          className="absolute bottom-1.5 left-1/2 -translate-x-1/2 text-faint"
        />
      </div>
    );
  }
  if (item.kind === 'app' && item.url) {
    return (
      <a
        href={item.url}
        target="_blank"
        rel="noreferrer"
        style={style}
        className="dash-tile min-w-0 overflow-hidden"
        title={item.description || item.url}
      >
        {content}
      </a>
    );
  }
  return (
    <div style={style} className="dash-tile min-w-0 overflow-hidden">
      {content}
    </div>
  );
}
