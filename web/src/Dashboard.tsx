import {
  closestCenter,
  DndContext,
  KeyboardSensor,
  PointerSensor,
  useDroppable,
  useSensor,
  useSensors,
  type DragEndEvent,
  type DragOverEvent,
} from '@dnd-kit/core';
import {
  rectSortingStrategy,
  SortableContext,
  sortableKeyboardCoordinates,
  useSortable,
} from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';
import {
  Button,
  EmptyState,
  IconButton,
  ICONS,
  Menu,
  Nyu,
  TextInput,
  Wordmark,
} from '@uwusuite/design';
import { ChevronDown } from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { api, errorText, type Integration, type Status } from './api';
import { remembered, useLook, wallpaperStyle } from './appearance';
import {
  addItem,
  groupOf,
  KINDS,
  moveItem,
  newId,
  newItem,
  removeGroup,
  removeItem,
  shiftGroup,
  updateGroup,
  updateItem,
  type Appearance,
  type Board,
  type Group,
  type Item,
  type Kind,
} from './board';
import { ItemEditor } from './ItemEditor';
import { Search } from './Search';
import { Settings } from './Settings';
import { CELL, GAP, Tile } from './Tile';
import { toasts } from './toasts';

const STATUS_EVERY = 30_000;

interface Editing {
  item: Item;
  groupId: string;
  isNew: boolean;
}

export function Dashboard({ onSignedOut }: { onSignedOut: () => void }) {
  const [board, setBoard] = useState<Board | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  /** The board being edited; null outside edit mode. */
  const [draft, setDraft] = useState<Board | null>(null);
  const [saving, setSaving] = useState(false);
  const [statuses, setStatuses] = useState<Record<string, Status>>({});
  const [integrations, setIntegrations] = useState<Integration[]>([]);
  const [version, setVersion] = useState(0);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [searching, setSearching] = useState(false);
  const [settings, setSettings] = useState(false);

  const shown = draft ?? board;
  const appearance = shown?.appearance ?? remembered();
  useLook(appearance);

  const loadBoard = useCallback(() => {
    api
      .get<Board>('/api/board')
      .then((it) => {
        setBoard(it);
        setFailed(null);
      })
      .catch((error) => setFailed(errorText(error)));
  }, []);
  const loadIntegrations = useCallback(() => {
    api
      .get<Integration[]>('/api/integrations')
      .then(setIntegrations)
      .catch(() => {});
  }, []);

  useEffect(() => {
    loadBoard();
    loadIntegrations();
  }, [loadBoard, loadIntegrations]);

  useEffect(() => {
    const load = () =>
      api
        .get<Record<string, Status>>('/api/status')
        .then(setStatuses)
        .catch(() => {});
    void load();
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible') void load();
    }, STATUS_EVERY);
    const visible = () => document.visibilityState === 'visible' && void load();
    document.addEventListener('visibilitychange', visible);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', visible);
    };
  }, [version]);

  // ⌘K / Ctrl+K anywhere, and "/" outside text fields, open the search.
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      const typing =
        event.target instanceof HTMLElement &&
        event.target.closest('input, textarea, select, [contenteditable]');
      if (
        (event.key === 'k' && (event.metaKey || event.ctrlKey)) ||
        (event.key === '/' && !typing)
      ) {
        event.preventDefault();
        setSearching(true);
      }
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, []);

  const save = async (next: Board) => {
    await api.put('/api/board', next);
    setBoard(next);
    setVersion((it) => it + 1);
  };

  const finish = async () => {
    if (!draft) return;
    setSaving(true);
    try {
      await save(draft);
      setDraft(null);
      toasts.show('Gespeichert', { tone: 'success' });
    } catch (error) {
      toasts.show(errorText(error), { tone: 'error' });
    } finally {
      setSaving(false);
    }
  };

  /** Appearance changes save at once, in and outside edit mode. */
  const changeAppearance = (change: Partial<Appearance>) => {
    if (!board) return;
    const next = { ...board, appearance: { ...board.appearance, ...change } };
    setDraft((it) => (it ? { ...it, appearance: next.appearance } : it));
    setBoard(next);
    api.put('/api/board', next).catch((error) => toasts.show(errorText(error), { tone: 'error' }));
  };

  const signOut = async () => {
    await api.post('/api/auth/logout').catch(() => {});
    onSignedOut();
  };

  const integrationUrl = useMemo(() => {
    const byId = new Map(integrations.map((it) => [it.id, it.url]));
    return (item: Item) => (item.integration ? byId.get(item.integration) : undefined);
  }, [integrations]);

  const wallpaper = wallpaperStyle(appearance.wallpaper);
  const glass = (appearance.look ?? 'uwu') === 'glass';

  return (
    <div className="relative min-h-dvh">
      {glass && (
        <div
          aria-hidden
          className={`dash-wallpaper ${wallpaper.className}`}
          style={wallpaper.style}
        />
      )}
      <header className="dash-bar sticky top-0 z-20 flex items-center gap-3 px-4 py-2.5 phone:px-3">
        <div className="flex min-w-0 items-center gap-2">
          <Nyu shell="box" mood={draft ? 'uwu' : 'happy'} size={30} title="" />
          <Wordmark product="Dash" className="text-section phone:hidden" />
        </div>
        <div className="flex-1" />
        {draft ? (
          <>
            <Button variant="ghost" size="sm" onClick={() => setDraft(null)} disabled={saving}>
              Abbrechen
            </Button>
            <Button size="sm" icon={ICONS.done} busy={saving} onClick={() => void finish()}>
              Fertig
            </Button>
          </>
        ) : (
          <>
            <button
              type="button"
              onClick={() => setSearching(true)}
              className="flex h-9 items-center gap-2 rounded-full border border-hairline bg-surface/70 px-3 text-meta text-muted hover:text-ink"
            >
              <ICONS.search size={16} aria-hidden />
              <span className="phone:hidden">Suchen</span>
              <kbd className="rounded border border-hairline px-1.5 text-caption phone:hidden">
                ⌘K
              </kbd>
            </button>
            <IconButton
              icon={ICONS.edit}
              label="Bearbeiten"
              disabled={!board}
              onClick={() => board && setDraft(board)}
            />
            <IconButton
              icon={ICONS.settings}
              label="Einstellungen"
              onClick={() => setSettings(true)}
            />
          </>
        )}
      </header>

      <main className="relative mx-auto max-w-[1400px] px-4 pt-4 pb-16 phone:px-3">
        {failed && !shown ? (
          <EmptyState
            art={<Nyu shell="box" mood="sad" size={96} title="" />}
            title="Das Board lässt sich nicht laden"
            body={failed}
            action={<Button onClick={loadBoard}>Nochmal</Button>}
          />
        ) : shown ? (
          <BoardView
            board={shown}
            editing={!!draft}
            statuses={statuses}
            version={version}
            integrationUrl={integrationUrl}
            onChange={setDraft}
            onEdit={(item) =>
              setEditing({ item, groupId: groupOf(shown, item.id)?.id ?? '', isNew: false })
            }
            onAdd={(groupId, kind) => setEditing({ item: newItem(kind), groupId, isNew: true })}
            onStartEditing={() => board && setDraft(board)}
          />
        ) : null}
      </main>

      {editing && draft && (
        <ItemEditor
          item={editing.item}
          isNew={editing.isNew}
          integrations={integrations}
          onClose={() => setEditing(null)}
          onSave={(item) => {
            setDraft(
              editing.isNew ? addItem(draft, editing.groupId, item) : updateItem(draft, item),
            );
            setEditing(null);
          }}
        />
      )}
      {shown && (
        <Search
          open={searching}
          board={shown}
          statuses={statuses}
          onClose={() => setSearching(false)}
        />
      )}
      <Settings
        open={settings}
        onClose={() => setSettings(false)}
        appearance={appearance}
        onAppearance={changeAppearance}
        integrations={integrations}
        onIntegrationsChanged={() => {
          loadIntegrations();
          setVersion((it) => it + 1);
        }}
        onImported={() => {
          setDraft(null);
          loadBoard();
          setVersion((it) => it + 1);
        }}
        onSignOut={() => void signOut()}
      />
    </div>
  );
}

/** How many cells fit across, measured; spans are clamped to it so nothing overflows. */
function useColumns(ref: React.RefObject<HTMLElement | null>): number {
  const [columns, setColumns] = useState(8);
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => {
      const width = entry?.contentRect.width ?? 0;
      setColumns(Math.max(2, Math.floor((width + GAP) / (CELL + GAP))));
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  return columns;
}

const GROUP_PREFIX = 'group:';

function BoardView({
  board,
  editing,
  statuses,
  version,
  integrationUrl,
  onChange,
  onEdit,
  onAdd,
  onStartEditing,
}: {
  board: Board;
  editing: boolean;
  statuses: Record<string, Status>;
  version: number;
  integrationUrl: (item: Item) => string | undefined;
  onChange: (board: Board) => void;
  onEdit: (item: Item) => void;
  onAdd: (groupId: string, kind: Kind) => void;
  onStartEditing: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const columns = useColumns(ref);
  const [dragging, setDragging] = useState<string | null>(null);
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 6 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );

  /** Where a drop on `overId` puts things: the group, and the index in it. */
  const target = (overId: string): { group: string; index?: number } | null => {
    if (overId.startsWith(GROUP_PREFIX)) return { group: overId.slice(GROUP_PREFIX.length) };
    const group = groupOf(board, overId);
    if (!group) return null;
    return { group: group.id, index: group.items.findIndex((it) => it.id === overId) };
  };

  // Into another group while dragging, so the tile shows where it will land.
  const dragOver = ({ active, over }: DragOverEvent) => {
    if (!over || active.id === over.id) return;
    const to = target(String(over.id));
    const from = groupOf(board, String(active.id));
    if (!to || !from || from.id === to.group) return;
    onChange(moveItem(board, String(active.id), to.group, to.index));
  };
  const dragEnd = ({ active, over }: DragEndEvent) => {
    setDragging(null);
    if (!over || active.id === over.id) return;
    const to = target(String(over.id));
    if (to) onChange(moveItem(board, String(active.id), to.group, to.index));
  };

  const empty = board.groups.every((group) => group.items.length === 0);

  return (
    <div ref={ref}>
      {empty && !editing ? (
        <EmptyState
          art={<Nyu shell="box" mood="sleepy" size={96} title="" />}
          title="Noch nichts auf dem Board"
          body="Füge Apps und Widgets hinzu – oder hol dir alles aus Homarr in den Einstellungen."
          action={
            <Button icon={ICONS.edit} onClick={onStartEditing}>
              Bearbeiten
            </Button>
          }
        />
      ) : (
        <DndContext
          sensors={sensors}
          collisionDetection={closestCenter}
          onDragStart={({ active }) => setDragging(String(active.id))}
          onDragOver={dragOver}
          onDragEnd={dragEnd}
          onDragCancel={() => setDragging(null)}
        >
          <div className="flex flex-col gap-6">
            {board.groups.map((group, index) => (
              <GroupView
                key={group.id}
                group={group}
                first={index === 0}
                last={index === board.groups.length - 1}
                only={board.groups.length === 1}
                columns={columns}
                editing={editing}
                dragging={dragging}
                statuses={statuses}
                version={version}
                integrationUrl={integrationUrl}
                onGroup={(change) => onChange(updateGroup(board, group.id, change))}
                onShift={(by) => onChange(shiftGroup(board, group.id, by))}
                onRemoveGroup={() => onChange(removeGroup(board, group.id))}
                onEdit={onEdit}
                onRemove={(item) => onChange(removeItem(board, item.id))}
                onAdd={(kind) => onAdd(group.id, kind)}
              />
            ))}
          </div>
        </DndContext>
      )}
      {editing && (
        <div className="mt-6 flex justify-center">
          <Button
            variant="secondary"
            icon={ICONS.add}
            onClick={() =>
              onChange({
                ...board,
                groups: [
                  ...board.groups,
                  { id: newId(), title: 'Neue Gruppe', collapsed: false, items: [] },
                ],
              })
            }
          >
            Gruppe hinzufügen
          </Button>
        </div>
      )}
    </div>
  );
}

function GroupView({
  group,
  first,
  last,
  only,
  columns,
  editing,
  dragging,
  statuses,
  version,
  integrationUrl,
  onGroup,
  onShift,
  onRemoveGroup,
  onEdit,
  onRemove,
  onAdd,
}: {
  group: Group;
  first: boolean;
  last: boolean;
  only: boolean;
  columns: number;
  editing: boolean;
  dragging: string | null;
  statuses: Record<string, Status>;
  version: number;
  integrationUrl: (item: Item) => string | undefined;
  onGroup: (change: Partial<Group>) => void;
  onShift: (by: -1 | 1) => void;
  onRemoveGroup: () => void;
  onEdit: (item: Item) => void;
  onRemove: (item: Item) => void;
  onAdd: (kind: Kind) => void;
}) {
  const { setNodeRef, isOver } = useDroppable({ id: GROUP_PREFIX + group.id, disabled: !editing });
  const collapsed = group.collapsed && !editing;
  const kinds = Object.entries(KINDS) as [Kind, (typeof KINDS)[Kind]][];

  return (
    <section aria-label={group.title || 'Start'}>
      {editing ? (
        <div className="mb-2 flex flex-wrap items-center gap-2">
          <TextInput
            value={group.title}
            onChange={(event) => onGroup({ title: event.target.value })}
            placeholder="Ohne Überschrift"
            aria-label="Name der Gruppe"
            className="h-9 max-w-xs"
          />
          <IconButton
            size="sm"
            icon={ICONS.moveUp}
            label="Nach oben"
            disabled={first}
            onClick={() => onShift(-1)}
          />
          <IconButton
            size="sm"
            icon={ICONS.moveDown}
            label="Nach unten"
            disabled={last}
            onClick={() => onShift(1)}
          />
          <IconButton
            size="sm"
            icon={ICONS.delete}
            label="Gruppe entfernen"
            disabled={only}
            onClick={onRemoveGroup}
          />
          <div className="flex-1" />
          <Menu
            align="end"
            trigger={({ toggle, ...props }) => (
              <Button {...props} size="sm" variant="secondary" icon={ICONS.add} onClick={toggle}>
                Kachel
              </Button>
            )}
            items={kinds.map(([kind, it]) => ({ label: it.label, onSelect: () => onAdd(kind) }))}
          />
        </div>
      ) : (
        group.title && (
          <button
            type="button"
            onClick={() => onGroup({ collapsed: !group.collapsed })}
            aria-expanded={!collapsed}
            className="dash-on-wallpaper mb-2 flex items-center gap-1.5 text-meta font-bold tracking-wide text-muted uppercase"
          >
            <ChevronDown
              size={16}
              aria-hidden
              className={`transition-transform duration-[var(--uwu-duration-fast)] ${collapsed ? '-rotate-90' : ''}`}
            />
            {group.title}
          </button>
        )
      )}
      {!collapsed && (
        <SortableContext
          items={group.items.map((it) => it.id)}
          strategy={rectSortingStrategy}
          disabled={!editing}
        >
          <div
            ref={setNodeRef}
            className={`grid ${editing ? 'min-h-[100px] rounded-[var(--uwu-radius-card)] outline-2 outline-dashed outline-offset-4' : ''} ${isOver ? 'outline-pink' : 'outline-hairline'}`}
            style={{
              gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
              gridAutoRows: `${CELL}px`,
              gap: GAP,
            }}
          >
            {group.items.map((item) => (
              <SortableTile
                key={item.id}
                item={item}
                span={Math.min(Math.max(1, item.w), columns)}
                status={statuses[item.id]}
                version={version}
                editing={editing}
                dragging={dragging === item.id}
                integrationUrl={integrationUrl(item)}
                onEdit={() => onEdit(item)}
                onRemove={() => onRemove(item)}
              />
            ))}
          </div>
        </SortableContext>
      )}
    </section>
  );
}

function SortableTile(props: Omit<React.ComponentProps<typeof Tile>, 'ref' | 'style'>) {
  const { attributes, listeners, setNodeRef, transform, transition } = useSortable({
    id: props.item.id,
    disabled: !props.editing,
  });
  if (!props.editing) return <Tile {...props} />;
  return (
    <Tile
      {...props}
      {...attributes}
      {...listeners}
      ref={setNodeRef}
      style={{ transform: CSS.Translate.toString(transform), transition }}
    />
  );
}
