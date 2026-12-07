// The route is the guide with a profile laid over it: hidden/edited/added steps
// and extra notes. Also: which section a zone change should move to, trigger
// checks for gem setups and reminders, and PoE2's XP penalty.

import type { Guide, NoteType, Profile, Trigger } from './types.ts';
import { normalizeZone } from './zones.ts';

export interface RouteStep {
  kind: 'step';
  id: string;
  text: string;
  optional?: boolean;
  league?: string;
  source: 'guide' | 'profile';
  edited?: boolean;
  hidden?: boolean;
}

export interface RouteNote {
  kind: 'note';
  type: NoteType | 'profile';
  label?: string;
  text: string;
  league?: string;
}

export type RouteItem = RouteStep | RouteNote;

export interface RouteSection {
  id: string;
  index: number;
  actId: string;
  actShort: string;
  actTitle: string;
  name: string;
  level?: string;
  town?: boolean;
  areas: string[];
  items: RouteItem[];
}

export function buildRoute(guide: Guide, profile: Profile | null, keepHidden = false): RouteSection[] {
  const hidden = new Set(profile?.hiddenSteps ?? []);
  const edited = profile?.editedSteps ?? {};
  const out: RouteSection[] = [];
  for (const act of guide.acts) {
    for (const s of act.sections) {
      const items: RouteItem[] = [];
      for (const text of profile?.sectionNotes[s.id] ?? []) {
        if (text.trim()) items.push({ kind: 'note', type: 'profile', text });
      }
      const added = profile?.addedSteps[s.id] ?? [];
      const pushAdded = (after: string) => {
        for (const a of added) {
          if ((a.after ?? '') === after) items.push({ kind: 'step', id: a.id, text: a.text, source: 'profile' });
        }
      };
      pushAdded('');
      for (const it of s.items) {
        if (it.kind === 'note') {
          items.push({ kind: 'note', type: it.type, label: it.label, text: it.text, league: it.league });
          continue;
        }
        const isHidden = hidden.has(it.id);
        if (!isHidden || keepHidden) {
          items.push({
            kind: 'step',
            id: it.id,
            text: edited[it.id] ?? it.text,
            optional: it.optional,
            league: it.league,
            source: 'guide',
            edited: it.id in edited || undefined,
            hidden: isHidden || undefined,
          });
        }
        pushAdded(it.id);
      }
      // Added steps whose anchor no longer exists (guide changed) go last.
      const placed = new Set(items.map((i) => (i.kind === 'step' ? i.id : '')));
      for (const a of added) {
        if (!placed.has(a.id)) items.push({ kind: 'step', id: a.id, text: a.text, source: 'profile' });
      }
      out.push({
        id: s.id,
        index: out.length,
        actId: act.id,
        actShort: act.short,
        actTitle: act.title,
        name: s.name,
        level: s.level,
        town: s.town,
        areas: s.areas,
        items,
      });
    }
  }
  return out;
}

/**
 * Where a zone change should take the route, or -1 to stay put.
 * - Already in a section for this zone: stay.
 * - Forward: the first later section for this zone. Town visits only count
 *   when the route says the town is next (a quick trip to sell is not progress).
 * - Backward: the nearest earlier non-town section, for revisits.
 */
export function matchSection(
  route: RouteSection[],
  current: number,
  zoneName: string,
  aliases?: Record<string, string>,
): number {
  const n = normalizeZone(zoneName, aliases);
  if (route[current]?.areas.includes(n)) return current;
  for (let i = current + 1; i < route.length; i++) {
    const s = route[i];
    if (!s.areas.includes(n)) continue;
    if (s.town && i !== current + 1) continue;
    return i;
  }
  for (let i = current - 1; i >= 0; i--) {
    const s = route[i];
    if (!s.town && s.areas.includes(n)) return i;
  }
  return -1;
}

export function triggerMet(
  t: Trigger,
  level: number | null,
  sectionIndex: number,
  indexById: Map<string, number>,
): boolean {
  if ('level' in t) return level != null && level >= t.level;
  const i = indexById.get(t.section);
  return i != null && sectionIndex >= i;
}

export function describeTrigger(t: Trigger, route: RouteSection[]): string {
  if ('level' in t) return `level ${t.level}`;
  const s = route.find((r) => r.id === t.section);
  return s ? s.name : 'an unknown zone';
}

/** PoE XP multiplier for a character level vs area level (1 = no penalty). */
export function xpMultiplier(charLevel: number, areaLevel: number): number {
  const safe = Math.floor(3 + charLevel / 16);
  const over = Math.max(Math.abs(charLevel - areaLevel) - safe, 0);
  const m = Math.pow((charLevel + 5) / (charLevel + 5 + Math.pow(over, 2.5)), 1.5);
  return Math.max(m, 0.01);
}
