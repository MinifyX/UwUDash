// The board: groups of tiles, as the server keeps it, and the few things done to it.

export type Kind =
  | 'app'
  | 'clock'
  | 'weather'
  | 'rss'
  | 'immich'
  | 'kuma'
  | 'docker'
  | 'proxmox'
  | 'loki'
  | 'prometheus'
  | 'note';

export interface Item {
  id: string;
  kind: Kind;
  w: number;
  h: number;
  name: string;
  url: string;
  icon: string;
  description: string;
  ping_url: string;
  ping: boolean;
  integration?: string | null;
  options: Record<string, unknown>;
}

export interface Group {
  id: string;
  /** Empty: no header, the row at the top. */
  title: string;
  collapsed: boolean;
  items: Item[];
}

export type Look = 'uwu' | 'glass';

export interface Appearance {
  look?: Look;
  theme?: 'system' | 'light' | 'dark';
  contrast?: 'system' | 'normal' | 'high';
  motion?: 'system' | 'on' | 'off';
  /** A preset's name or an uploaded picture's URL. */
  wallpaper?: string;
}

export interface Board {
  groups: Group[];
  appearance: Appearance;
}

/** What each kind is called, and how big a new one starts. */
export const KINDS: Record<Kind, { label: string; w: number; h: number }> = {
  app: { label: 'App', w: 1, h: 1 },
  clock: { label: 'Uhr', w: 2, h: 1 },
  weather: { label: 'Wetter', w: 2, h: 1 },
  rss: { label: 'RSS-Feed', w: 3, h: 3 },
  immich: { label: 'Immich', w: 2, h: 1 },
  kuma: { label: 'Uptime Kuma', w: 3, h: 2 },
  docker: { label: 'Docker', w: 3, h: 2 },
  proxmox: { label: 'Proxmox', w: 3, h: 2 },
  loki: { label: 'Fehler (Loki)', w: 4, h: 2 },
  prometheus: { label: 'Host-Werte (Prometheus)', w: 3, h: 2 },
  note: { label: 'Notiz', w: 2, h: 1 },
};

export function newId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(9));
  return Array.from(bytes, (byte) => 'abcdefghijklmnopqrstuvwxyz0123456789'[byte % 36]).join('');
}

export function newItem(kind: Kind): Item {
  return {
    id: newId(),
    kind,
    w: KINDS[kind].w,
    h: KINDS[kind].h,
    name: '',
    url: '',
    icon: '',
    description: '',
    ping_url: '',
    ping: true,
    integration: null,
    options: kind === 'clock' ? { date: true } : {},
  };
}

export function allItems(board: Board): Item[] {
  return board.groups.flatMap((group) => group.items);
}

/** The group an item is in. */
export function groupOf(board: Board, itemId: string): Group | undefined {
  return board.groups.find((group) => group.items.some((item) => item.id === itemId));
}

/** Moves an item to `index` in group `to` (to the end without an index). */
export function moveItem(board: Board, itemId: string, to: string, index?: number): Board {
  const from = groupOf(board, itemId);
  const item = from?.items.find((it) => it.id === itemId);
  if (!from || !item || !board.groups.some((group) => group.id === to)) return board;
  const groups = board.groups.map((group) => ({
    ...group,
    items: group.items.filter((it) => it.id !== itemId),
  }));
  const target = groups.find((group) => group.id === to)!;
  const at =
    index === undefined ? target.items.length : Math.max(0, Math.min(index, target.items.length));
  target.items.splice(at, 0, item);
  return { ...board, groups };
}

export function updateItem(board: Board, item: Item): Board {
  return {
    ...board,
    groups: board.groups.map((group) => ({
      ...group,
      items: group.items.map((it) => (it.id === item.id ? item : it)),
    })),
  };
}

export function removeItem(board: Board, itemId: string): Board {
  return {
    ...board,
    groups: board.groups.map((group) => ({
      ...group,
      items: group.items.filter((it) => it.id !== itemId),
    })),
  };
}

export function addItem(board: Board, groupId: string, item: Item): Board {
  return {
    ...board,
    groups: board.groups.map((group) =>
      group.id === groupId ? { ...group, items: [...group.items, item] } : group,
    ),
  };
}

export function updateGroup(board: Board, groupId: string, change: Partial<Group>): Board {
  return {
    ...board,
    groups: board.groups.map((group) => (group.id === groupId ? { ...group, ...change } : group)),
  };
}

/** Moves a group one place up (-1) or down (+1). */
export function shiftGroup(board: Board, groupId: string, by: -1 | 1): Board {
  const index = board.groups.findIndex((group) => group.id === groupId);
  const to = index + by;
  if (index < 0 || to < 0 || to >= board.groups.length) return board;
  const groups = [...board.groups];
  [groups[index], groups[to]] = [groups[to]!, groups[index]!];
  return { ...board, groups };
}

/** Removes a group; its tiles go to the group above it (or the next one), never lost. */
export function removeGroup(board: Board, groupId: string): Board {
  const index = board.groups.findIndex((group) => group.id === groupId);
  const group = board.groups[index];
  if (!group || board.groups.length === 1) return board;
  const heir = board.groups[index > 0 ? index - 1 : 1]!;
  return {
    ...board,
    groups: board.groups
      .filter((it) => it.id !== groupId)
      .map((it) => (it.id === heir.id ? { ...it, items: [...it.items, ...group.items] } : it)),
  };
}

/** What a tile is called in lists and the search. */
export function itemTitle(item: Item): string {
  return item.name || KINDS[item.kind].label;
}

/** Tiles whose name, address or description has every word of the query, best first. */
export function search(board: Board, query: string): Item[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const items = allItems(board).filter((item) => item.url);
  if (!words.length) return items;
  const scored = items.flatMap((item) => {
    const name = itemTitle(item).toLowerCase();
    const rest = `${item.url} ${item.description}`.toLowerCase();
    if (!words.every((word) => name.includes(word) || rest.includes(word))) return [];
    const score = name.startsWith(words[0]!) ? 0 : name.includes(words[0]!) ? 1 : 2;
    return [{ item, score }];
  });
  return scored.sort((a, b) => a.score - b.score).map(({ item }) => item);
}
