import { describe, expect, it } from 'vitest';
import * as f from './format';

const plain = (text: string) => text.replace(/\u202f/g, ' ');
const bytes = (value: unknown) => plain(f.bytes(value));
const duration = (value: unknown) => plain(f.duration(value));
const ago = (value: number | null, now?: number) => plain(f.ago(value, now));
const percent = f.percent;

describe('format', () => {
  it('bytes in base 1000', () => {
    expect(bytes(512)).toBe('512 B');
    expect(bytes(1_500_000)).toBe('1,5 MB');
    expect(bytes(250e9)).toBe('250 GB');
    expect(bytes('x')).toBe('–');
  });
  it('percent is clamped and safe', () => {
    expect(percent(1, 4)).toBe(25);
    expect(percent(5, 4)).toBe(100);
    expect(percent(1, 0)).toBe(0);
  });
  it('durations', () => {
    expect(duration(90061)).toBe('1 T 1 Std.');
    expect(duration(3720)).toBe('1 Std. 2 Min.');
    expect(duration(0)).toBe('–');
  });
  it('ago', () => {
    const now = 1_000_000_000_000;
    expect(ago(now / 1000 - 20, now)).toBe('gerade eben');
    expect(ago(now / 1000 - 300, now)).toBe('vor 5 Min.');
    expect(ago(now / 1000 - 86400, now)).toBe('gestern');
    expect(ago(null)).toBe('');
  });
});
