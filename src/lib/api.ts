import { invoke } from '@tauri-apps/api/core';
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event';
import bundledGuide from '../../data/guides/domistae.json';
import areaMapJson from '../../data/areas.json';
import type { GameState, Guide, OverlayState, Profile, Progress, Settings, LevelEvent, AreaEvent, LogStatus } from './types.ts';
import type { AreaMap } from './zones.ts';

export const areaMap = areaMapJson as unknown as AreaMap;
export const BUNDLED_GUIDE = bundledGuide as unknown as Guide;

export const api = {
  getSettings: () => invoke<Settings>('get_settings'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  getGameState: () => invoke<GameState>('get_game_state'),
  getOverlayState: () => invoke<OverlayState>('get_overlay_state'),
  setOverlayHidden: (hidden: boolean | null) => invoke<void>('set_overlay_hidden', { hidden }),
  refocusGame: () => invoke<void>('refocus_game'),
  listProfiles: () => invoke<Profile[]>('list_profiles'),
  saveProfile: (profile: Profile) => invoke<void>('save_profile', { profile }),
  deleteProfile: (id: string) => invoke<void>('delete_profile', { id }),
  getProgress: () => invoke<Progress | null>('get_progress'),
  saveProgress: (progress: Progress) => invoke<void>('save_progress', { progress }),
  loadGuide: (id: string) => invoke<string | null>('load_guide', { id }),
  saveGuide: (id: string, json: string) => invoke<void>('save_guide', { id, json }),
  deleteGuide: (id: string) => invoke<void>('delete_guide', { id }),
  detectLogPaths: () => invoke<string[]>('detect_log_paths'),
  configDir: () => invoke<string>('config_dir'),
  openEditor: (tab?: string) => invoke<void>('open_editor', { tab: tab ?? null }),
  saveOverlayPosition: (x: number, y: number) => invoke<void>('save_overlay_position', { x, y }),
  resetOverlayPosition: () => invoke<void>('reset_overlay_position'),
};

export async function loadGuide(): Promise<{ guide: Guide; custom: boolean }> {
  try {
    const raw = await api.loadGuide('domistae');
    if (raw) {
      const g = JSON.parse(raw) as Guide;
      if (g.acts?.length) return { guide: g, custom: true };
    }
  } catch {
    /* fall back to the bundled copy */
  }
  return { guide: BUNDLED_GUIDE, custom: false };
}

type Events = {
  'game:area': AreaEvent;
  'game:level': LevelEvent;
  'game:snapshot': GameState;
  'game:log': LogStatus;
  'overlay:state': OverlayState;
  hotkey: string;
  'settings:changed': Settings;
  'profiles:changed': null;
  'guide:changed': string;
  'progress:reset': null;
  'progress:goto': string;
  'editor:tab': string;
};

export function on<K extends keyof Events>(name: K, cb: (payload: Events[K]) => void): Promise<UnlistenFn> {
  return listen<Events[K]>(name, (e) => cb(e.payload));
}

export function send<K extends keyof Events>(name: K, payload: Events[K]): Promise<void> {
  return emit(name, payload);
}
