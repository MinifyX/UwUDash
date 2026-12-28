// The look: UwU or glass, the theme, the wallpaper. Kept on the board so every device shows the
// same, and in localStorage so the first paint already has it (public/boot.js).

import { useAppearance } from '@uwusuite/design';
import { useEffect } from 'react';
import type { Appearance } from './board';

export const STORAGE_KEY = 'uwudash-appearance';

export const WALLPAPERS = [
  { id: 'dawn', label: 'Morgenrot' },
  { id: 'lagoon', label: 'Lagune' },
  { id: 'night', label: 'Nacht' },
  { id: 'plum', label: 'Pflaume' },
] as const;

export function remembered(): Appearance {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') as Appearance;
  } catch {
    return {};
  }
}

/** Applies the look to <html> and remembers it for the next first paint. */
export function useLook(appearance: Appearance) {
  useAppearance({
    theme: appearance.theme ?? 'system',
    contrast: appearance.contrast ?? 'system',
    motion: appearance.motion ?? 'system',
  });
  const look = appearance.look ?? 'uwu';
  useEffect(() => {
    document.documentElement.dataset.look = look;
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(appearance));
    } catch {
      // Private windows: the next load starts in the default look, that's all.
    }
  }, [appearance, look]);
}

/** The class or picture for the wallpaper. */
export function wallpaperStyle(wallpaper: string | undefined): {
  className: string;
  style?: React.CSSProperties;
} {
  if (wallpaper && /^(\/api\/media\/|https:\/\/)/.test(wallpaper)) {
    return { className: '', style: { backgroundImage: `url("${wallpaper.replace(/"/g, '')}")` } };
  }
  const preset = WALLPAPERS.find((it) => it.id === wallpaper) ?? WALLPAPERS[0];
  return { className: `wallpaper-${preset.id}` };
}
