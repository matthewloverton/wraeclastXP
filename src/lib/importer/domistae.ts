// Converts Domistae's PoE2 leveling guide (https://domistae.github.io/poe2-leveling/,
// MIT (c) 2026 domistae) into our Guide JSON. Uses only standard DOM APIs so it
// runs both in the app (DOMParser) and in Node (linkedom) via tools/import-guide.ts.
// Pages are discovered from the act tabs, so new acts (1.0) are picked up as
// soon as the site links them.

import type { Guide, GuideAct, GuideItem, GuideSection, NoteType } from '../types.ts';
import { type AreaMap, knownZones, normalizeZone, townZones } from '../zones.ts';

export const DOMISTAE_RAW = 'https://raw.githubusercontent.com/domistae/poe2-leveling/main/';
export const DOMISTAE_SITE = 'https://domistae.github.io/poe2-leveling/';
const FIRST_PAGE = 'poe2_act1_guide.html';

export interface ImportOptions {
  parse: (html: string) => Document;
  fetchPage: (file: string) => Promise<string>;
  areaMap: AreaMap;
}

interface Flags {
  optional?: boolean;
  label?: string;
}

const TEXT_NODE = 3;
const ELEMENT_NODE = 1;

function clean(s: string | null | undefined): string {
  return (s ?? '').replace(/[[\]]/g, '').replace(/\s+/g, ' ').trim();
}

function rewardKind(cls: DOMTokenList): string {
  for (const [c, k] of [
    ['gem', 'rgem'],
    ['perm', 'perm'],
    ['optional', 'opt'],
    ['craft', 'craft'],
    ['asc', 'asc'],
    ['map', 'map'],
  ] as const) {
    if (cls.contains(c)) return k;
  }
  return 'reward';
}

function wrap(raw: string, mark: string): string {
  const t = raw.trim();
  if (!t) return raw;
  const lead = raw.match(/^\s*/)![0];
  const trail = raw.match(/\s*$/)![0];
  return `${lead}${mark}${t}${mark}${trail}`;
}

function toMarkup(node: Node, flags: Flags): string {
  if (node.nodeType === TEXT_NODE) return (node.textContent ?? '').replace(/[[\]]/g, '');
  if (node.nodeType !== ELEMENT_NODE) return '';
  const el = node as Element;
  const tag = el.tagName.toLowerCase();
  const cls = el.classList;
  const inner = () => Array.from(el.childNodes).map((n) => toMarkup(n, flags)).join('');
  if (tag === 'svg' || tag === 'button' || tag === 'script' || tag === 'style') return '';
  if (tag === 'br') return ' ';
  if (tag === 'span') {
    if (cls.contains('skip')) {
      flags.optional = true;
      return '';
    }
    if (cls.contains('label')) {
      flags.label = clean(el.textContent);
      return '';
    }
    if (cls.contains('icon')) return '';
    if (cls.contains('reward-tag')) return `[${rewardKind(cls)}:${clean(el.textContent)}]`;
    for (const k of ['boss', 'npc', 'loc', 'item'] as const) {
      if (cls.contains(k)) return `[${k}:${clean(el.textContent)}]`;
    }
    return inner();
  }
  if (tag === 'strong' || tag === 'b') return wrap(inner(), '**');
  if (tag === 'em' || tag === 'i') return wrap(inner(), '*');
  return inner();
}

function markup(el: Element | null): { text: string; flags: Flags } {
  const flags: Flags = {};
  if (!el) return { text: '', flags };
  const text = toMarkup(el, flags).replace(/\s+/g, ' ').replace(/\*\*\s*\*\*/g, '').trim();
  return { text, flags };
}

function noteType(cls: DOMTokenList): NoteType {
  if (cls.contains('league')) return 'league';
  if (cls.contains('cue')) return 'cue';
  if (cls.contains('change')) return 'change';
  if (cls.contains('warn') || cls.contains('warning')) return 'warn';
  if (cls.contains('success')) return 'success';
  return 'tip';
}

function headerName(h: Element): string {
  const own = Array.from(h.childNodes)
    .filter((n) => n.nodeType === TEXT_NODE)
    .map((n) => n.textContent ?? '')
    .join(' ');
  return own.replace(/[⚠⚠️]/g, '').replace(/\s+/g, ' ').trim();
}

export function parseLeagues(js: string): Guide['leagues'] {
  const at = js.indexOf('POE2_LEAGUES');
  const body = at >= 0 ? js.slice(at) : '';
  const out: Guide['leagues'] = {};
  const re = /'([\w-]+)'\s*:\s*\{\s*name:\s*'([^']*)'(?:\s*,\s*short:\s*'([^']*)')?/g;
  for (const m of body.matchAll(re)) out[m[1]] = m[3] ? { name: m[2], short: m[3] } : { name: m[2] };
  return out;
}

function parseAct(doc: Document, page: string, map: AreaMap, leagues: Guide['leagues']): GuideAct {
  const known = knownZones(map);
  const towns = townZones(map);
  const id = page.replace(/^poe2_/, '').replace(/_guide\.html$/, '');
  const num = clean(doc.querySelector('.act-num')?.textContent);
  const tab = clean(doc.querySelector('.act-tab.current')?.textContent);
  const short = num || (/^interlude/i.test(tab) ? 'Int' : tab.slice(0, 3));
  const meta = clean(doc.querySelector('.act-meta')?.textContent);
  const act: GuideAct = {
    id,
    short,
    title: clean(doc.querySelector('.act-title h1')?.textContent),
    level: meta.match(/Lvl\s*([\d–-]+)/)?.[1],
    rewards: Array.from(doc.querySelectorAll('.act-rewards .act-chip')).map((c) => clean(c.textContent)),
    notes: Array.from(doc.querySelectorAll('main details.info-box li'))
      .map((li) => markup(li).text)
      .filter(Boolean),
    sections: [],
  };

  let section: GuideSection | null = null;
  const leagueOk = (el: Element) => {
    const key = el.getAttribute('data-league');
    return !key || key in leagues;
  };
  for (const el of Array.from(doc.querySelectorAll('main .zone-header, main .step, main .note'))) {
    const cls = el.classList;
    if (cls.contains('zone-header')) {
      const name = headerName(el);
      // "Clearfell Encampment (End of Act)" is still Clearfell Encampment.
      const norm = normalizeZone(name.replace(/\s*\([^)]*\)/g, ' '), map.aliases);
      const wp = el.querySelector('.wp');
      let sid = `${id}/${el.id || normalizeZone(name).replace(/ /g, '-')}`;
      // Town revisits share a heading; keep ids unique and stable by order.
      const base = sid;
      for (let n = 2; act.sections.some((x) => x.id === sid); n++) sid = `${base}-${n}`;
      section = {
        id: sid,
        act: id,
        name,
        level: clean(el.querySelector('.lvl')?.textContent).replace(/^Lvl\s*/i, '') || undefined,
        town: !!wp?.classList.contains('town') || towns.has(norm),
        waypoint: !!wp && !wp.classList.contains('town'),
        areas: [norm],
        items: [],
      };
      act.sections.push(section);
      continue;
    }
    if (!section || !leagueOk(el)) continue;
    let item: GuideItem;
    if (cls.contains('step')) {
      const { text, flags } = markup(el.querySelector('.step-content'));
      if (!text) continue;
      item = { kind: 'step', id: `${id}:${el.getAttribute('data-step') ?? section.items.length}`, text };
      if (flags.optional) item.optional = true;
      const lg = el.getAttribute('data-league');
      if (lg) item.league = lg;
    } else {
      const { text, flags } = markup(el);
      if (!text) continue;
      item = { kind: 'note', type: noteType(cls), text };
      if (flags.label) item.label = flags.label;
      const lg = el.getAttribute('data-league');
      if (lg) item.league = lg;
    }
    section.items.push(item);
  }

  // Sections that span several zones (the Interludes) also match any known zone
  // named in their steps, so auto-advance works inside them.
  for (const s of act.sections) {
    if (known.has(s.areas[0])) continue;
    const zones = new Set<string>();
    const [, tail] = s.name.split(/\s+[—–-]\s+/);
    for (const part of (tail ?? '').split(',')) {
      const n = normalizeZone(part, map.aliases);
      if (known.has(n)) zones.add(n);
    }
    for (const it of s.items) {
      for (const m of it.text.matchAll(/\[loc:([^\]]+)\]/g)) {
        const n = normalizeZone(m[1], map.aliases);
        if (known.has(n)) zones.add(n);
      }
    }
    if (zones.size) s.areas = [...zones];
  }
  return act;
}

export async function importDomistae(opts: ImportOptions): Promise<Guide> {
  const first = opts.parse(await opts.fetchPage(FIRST_PAGE));
  const pages: string[] = [];
  for (const a of Array.from(first.querySelectorAll('.act-tabs a.act-tab'))) {
    const href = a.getAttribute('href') ?? '';
    if (/^poe2_[\w-]+_guide\.html$/.test(href) && !pages.includes(href)) pages.push(href);
  }
  if (!pages.includes(FIRST_PAGE)) pages.unshift(FIRST_PAGE);

  let leagues: Guide['leagues'] = {};
  try {
    leagues = parseLeagues(await opts.fetchPage('assets/league.js'));
  } catch {
    /* no league file: treat every league step as ended */
  }

  const acts: GuideAct[] = [];
  let patch: string | undefined;
  for (const page of pages) {
    const doc = page === FIRST_PAGE ? first : opts.parse(await opts.fetchPage(page));
    patch ??= clean(doc.querySelector('.act-meta')?.textContent).match(/(\d+\.\d+(?:\.\d+)?)\s*$/)?.[1];
    const act = parseAct(doc, page, opts.areaMap, leagues);
    if (act.sections.length) acts.push(act);
  }
  if (!acts.length) throw new Error('No zones found: the guide layout may have changed.');

  return {
    id: 'domistae',
    name: "Domistae's PoE2 leveling guide",
    author: 'domistae',
    patch,
    source: DOMISTAE_SITE,
    license: 'MIT License, Copyright (c) 2026 domistae',
    importedAt: new Date().toISOString(),
    leagues,
    acts,
  };
}
