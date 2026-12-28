import { describe, expect, it } from 'vitest';
import { moveItem, newItem, removeGroup, search, shiftGroup, type Board, type Item } from './board';

function app(id: string, name: string, url = `https://${id}.example.com`): Item {
  return { ...newItem('app'), id, name, url };
}

function board(): Board {
  return {
    appearance: {},
    groups: [
      { id: 'a', title: '', collapsed: false, items: [app('1', 'Immich'), app('2', 'Jellyfin')] },
      {
        id: 'b',
        title: 'Infra',
        collapsed: false,
        items: [app('3', 'Proxmox'), app('4', 'Uptime Kuma')],
      },
    ],
  };
}

const ids = (b: Board) => b.groups.map((group) => group.items.map((item) => item.id));

describe('moveItem', () => {
  it('reorders inside a group like arrayMove', () => {
    expect(ids(moveItem(board(), '1', 'a', 1))).toEqual([
      ['2', '1'],
      ['3', '4'],
    ]);
  });
  it('moves into another group at an index, or to its end', () => {
    expect(ids(moveItem(board(), '1', 'b', 1))).toEqual([['2'], ['3', '1', '4']]);
    expect(ids(moveItem(board(), '1', 'b'))).toEqual([['2'], ['3', '4', '1']]);
  });
  it('leaves the board alone for unknown ids', () => {
    const before = board();
    expect(moveItem(before, 'x', 'b')).toBe(before);
    expect(moveItem(before, '1', 'x')).toBe(before);
  });
});

describe('groups', () => {
  it('keep the tiles of a removed group', () => {
    expect(ids(removeGroup(board(), 'b'))).toEqual([['1', '2', '3', '4']]);
    expect(ids(removeGroup(board(), 'a'))).toEqual([['3', '4', '1', '2']]);
  });
  it('never removes the last one', () => {
    const one = removeGroup(board(), 'b');
    expect(removeGroup(one, 'a')).toBe(one);
  });
  it('shift within bounds', () => {
    expect(shiftGroup(board(), 'b', -1).groups.map((group) => group.id)).toEqual(['b', 'a']);
    const before = board();
    expect(shiftGroup(before, 'a', -1)).toBe(before);
  });
});

describe('search', () => {
  it('needs every word and ranks name prefixes first', () => {
    expect(search(board(), 'kuma').map((item) => item.id)).toEqual(['4']);
    expect(search(board(), 'up ku').map((item) => item.id)).toEqual(['4']);
    expect(search(board(), 'example').length).toBe(4);
    expect(search(board(), 'nothing here')).toEqual([]);
  });
  it('skips tiles without an address', () => {
    const b = board();
    b.groups[0]!.items.push({ ...newItem('clock'), id: 'c' });
    expect(search(b, '').map((item) => item.id)).not.toContain('c');
  });
});
