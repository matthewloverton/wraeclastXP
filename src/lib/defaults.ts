import type { Profile, Progress, Settings, UiSettings } from './types.ts';

export interface Ui extends UiSettings {
  activeProfile: string;
}

export const DEFAULT_UI: Ui = {
  scale: 1.15, // keep in sync with DEFAULT_SCALE in src-tauri/src/main.rs
  opacity: 0.6,
  showOptional: true,
  showLeague: true,
  showCues: true,
  showPatchNotes: false,
  showDone: true,
  autoAdvance: true,
  maxHeight: 620,
  activeProfile: 'default',
};

export function uiOf(s: Settings | null): Ui {
  return { ...DEFAULT_UI, ...((s?.ui ?? {}) as Partial<Ui>) };
}

/** The built-in profile: Domistae's route as-is. Never saved to disk. */
export const DEFAULT_PROFILE: Profile = {
  id: 'default',
  name: "Domistae's route",
  guide: 'domistae',
  description: 'The class-agnostic default. Create a profile from it to add gem setups, gear breakpoints and your own steps.',
  gemSetups: [],
  reminders: [],
  sectionNotes: {},
  hiddenSteps: [],
  editedSteps: {},
  addedSteps: {},
};

export function newId(prefix = ''): string {
  const r = Math.random().toString(36).slice(2, 8);
  return prefix ? `${prefix}-${r}` : r;
}

export function slug(s: string): string {
  return (
    s
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, '')
      .slice(0, 40) || 'profile'
  );
}

export function newProfile(name: string, className?: string): Profile {
  return {
    ...structuredClone(DEFAULT_PROFILE),
    id: `${slug(name)}-${newId()}`,
    name,
    className,
    description: '',
    updatedAt: new Date().toISOString(),
  };
}

export function emptyProgress(): Progress {
  return { section: '', done: {}, dismissed: {} };
}

export const CLASS_SUGGESTIONS = [
  'Warrior',
  'Monk',
  'Ranger',
  'Huntress',
  'Mercenary',
  'Sorceress',
  'Witch',
  'Druid',
  'Duelist',
  'Marauder',
  'Shadow',
  'Templar',
];
