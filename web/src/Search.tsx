import { Dialog, Icon, ICONS, StatusDot, TextInput } from '@uwusuite/design';
import { useEffect, useMemo, useState } from 'react';
import type { Status } from './api';
import { itemTitle, search, type Board } from './board';
import { AppIcon } from './Tile';

/** ⌘K: type, arrows, Enter opens the app in a new tab. Anything that isn't an app opens the web search. */
export function Search({
  open,
  board,
  statuses,
  onClose,
}: {
  open: boolean;
  board: Board;
  statuses: Record<string, Status>;
  onClose: () => void;
}) {
  const [query, setQuery] = useState('');
  const [selected, setSelected] = useState(0);
  const found = useMemo(() => search(board, query).slice(0, 12), [board, query]);

  useEffect(() => {
    if (open) {
      setQuery('');
      setSelected(0);
    }
  }, [open]);

  const go = (index: number) => {
    const item = found[index];
    const url = item
      ? item.url
      : query.trim() && `https://duckduckgo.com/?q=${encodeURIComponent(query.trim())}`;
    if (!url) return;
    window.open(url, '_blank', 'noopener,noreferrer');
    onClose();
  };

  return (
    <Dialog open={open} onClose={onClose} width="md" title="Suchen">
      <TextInput
        autoFocus
        value={query}
        placeholder="App suchen oder im Web suchen …"
        aria-label="Suchen"
        aria-controls="search-results"
        aria-activedescendant={found[selected] ? `search-${found[selected].id}` : undefined}
        onChange={(event) => {
          setQuery(event.target.value);
          setSelected(0);
        }}
        onKeyDown={(event) => {
          if (event.key === 'ArrowDown') {
            event.preventDefault();
            setSelected((it) => Math.min(it + 1, Math.max(0, found.length - 1)));
          } else if (event.key === 'ArrowUp') {
            event.preventDefault();
            setSelected((it) => Math.max(0, it - 1));
          } else if (event.key === 'Enter') {
            event.preventDefault();
            go(selected);
          }
        }}
      />
      <ul
        id="search-results"
        role="listbox"
        aria-label="Treffer"
        className="mt-3 flex max-h-[50vh] flex-col gap-0.5 overflow-y-auto"
      >
        {found.map((item, index) => {
          const status = item.ping ? statuses[item.id] : undefined;
          return (
            <li
              key={item.id}
              id={`search-${item.id}`}
              role="option"
              aria-selected={index === selected}
              onMouseEnter={() => setSelected(index)}
              onClick={() => go(index)}
              className={`flex cursor-pointer items-center gap-3 rounded-control px-3 py-2 ${index === selected ? 'bg-pink-tint' : ''}`}
            >
              <AppIcon item={item} size={28} />
              <div className="min-w-0 flex-1">
                <div className="truncate text-body font-semibold">{itemTitle(item)}</div>
                <div className="truncate text-meta text-muted">{item.description || item.url}</div>
              </div>
              {status && <StatusDot state={status.up ? 'online' : 'error'} />}
            </li>
          );
        })}
        {query.trim() && (
          <li
            role="option"
            aria-selected={found.length === 0}
            onClick={() => go(found.length)}
            className={`flex cursor-pointer items-center gap-3 rounded-control px-3 py-2 text-muted ${found.length === 0 ? 'bg-pink-tint' : ''}`}
          >
            <Icon icon={ICONS.openExternal} size="sm" />
            Im Web nach „{query.trim()}“ suchen
          </li>
        )}
      </ul>
    </Dialog>
  );
}
