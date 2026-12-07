// Shared data shapes. Guide text uses a tiny markup (see markup.ts):
//   [boss:Name] [npc:Name] [loc:Name] [item:Name] [gem:Name]
//   [reward:Text] [perm:Text] [opt:Text] [craft:Text] [asc:Text] [map:Text]
//   **bold**  *italic*

export interface GuideStep {
  kind: 'step';
  id: string;
  text: string;
  optional?: boolean;
  league?: string;
}

export type NoteType = 'tip' | 'cue' | 'change' | 'warn' | 'success' | 'league';

export interface GuideNote {
  kind: 'note';
  type: NoteType;
  label?: string;
  text: string;
  league?: string;
}

export type GuideItem = GuideStep | GuideNote;

export interface GuideSection {
  id: string;
  act: string;
  name: string;
  level?: string;
  town?: boolean;
  waypoint?: boolean;
  /** Normalised zone names that count as being in this section. */
  areas: string[];
  items: GuideItem[];
}

export interface GuideAct {
  id: string;
  /** Short label for the act plaque: "I", "II", ... or "Int". */
  short: string;
  title: string;
  level?: string;
  rewards: string[];
  notes: string[];
  sections: GuideSection[];
}

export interface Guide {
  id: string;
  name: string;
  author: string;
  patch?: string;
  source: string;
  license: string;
  importedAt: string;
  leagues: Record<string, { name: string; short?: string }>;
  acts: GuideAct[];
}

// ---------- profiles ----------

export type Trigger = { level: number } | { section: string };

export interface GemGroup {
  skill: string;
  supports: string[];
  note?: string;
}

export interface GemSetup {
  id: string;
  title: string;
  trigger: Trigger;
  groups: GemGroup[];
}

export type ReminderKind = 'gear' | 'tip' | 'vendor' | 'passive';

export interface Reminder {
  id: string;
  kind: ReminderKind;
  trigger: Trigger;
  text: string;
}

export interface ProfileStep {
  id: string;
  text: string;
  /** Guide step id this follows; empty = top of the section. */
  after?: string;
}

export interface Profile {
  id: string;
  name: string;
  className?: string;
  ascendancy?: string;
  guide: string;
  description?: string;
  gemSetups: GemSetup[];
  reminders: Reminder[];
  /** Extra notes per section id. */
  sectionNotes: Record<string, string[]>;
  hiddenSteps: string[];
  editedSteps: Record<string, string>;
  addedSteps: Record<string, ProfileStep[]>;
  updatedAt?: string;
}

// ---------- runtime ----------

export interface Progress {
  section: string;
  done: Record<string, true>;
  dismissed: Record<string, true>;
}

export interface UiSettings {
  scale: number;
  opacity: number;
  showOptional: boolean;
  showLeague: boolean;
  showCues: boolean;
  showPatchNotes: boolean;
  showDone: boolean;
  autoAdvance: boolean;
  maxHeight: number;
}

export interface Hotkeys {
  nextZone: string;
  prevZone: string;
  stepDone: string;
  stepUndo: string;
  toggleOverlay: string;
  toggleClickThrough: string;
}

export interface Settings {
  clientLog: string;
  hotkeys: Hotkeys;
  inventoryKey: string;
  closePanelKeys: string[];
  chatKey: string;
  hideOnInventory: boolean;
  zoneChangeClosesPanels: boolean;
  onlyWhenGameFocused: boolean;
  clickThrough: boolean;
  overlayPos: [number, number] | null;
  ui: Partial<UiSettings>;
}

export interface AreaEvent {
  id: string;
  level: number;
  name: string;
  time: string;
}

export interface LevelEvent {
  name: string;
  class: string;
  level: number;
  time: string;
}

export interface LogStatus {
  path: string | null;
  error: string | null;
}

export interface GameState {
  area: AreaEvent | null;
  character: LevelEvent | null;
  fresh: boolean;
  log: LogStatus;
}

export interface OverlayState {
  visible: boolean;
  focus: 'game' | 'ours' | 'other';
  inventoryOpen: boolean;
  userHidden: boolean;
  clickThrough: boolean;
}
