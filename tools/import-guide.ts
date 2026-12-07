// Regenerate data/guides/domistae.json from Domistae's guide.
//   npm run import-guide                 # latest from GitHub
//   npm run import-guide -- <local-dir>  # from a local clone of domistae/poe2-leveling
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { DOMParser } from 'linkedom';
import { DOMISTAE_RAW, importDomistae } from '../src/lib/importer/domistae.ts';
import type { AreaMap } from '../src/lib/zones.ts';

const src = process.argv[2] ?? DOMISTAE_RAW;
const remote = /^https?:/.test(src);
const fetchPage = remote
  ? async (f: string) => {
      const r = await fetch(new URL(f, src.endsWith('/') ? src : src + '/'));
      if (!r.ok) throw new Error(`${f}: HTTP ${r.status}`);
      return r.text();
    }
  : (f: string) => readFile(join(src, f), 'utf8');

const areaMap = JSON.parse(await readFile('data/areas.json', 'utf8')) as AreaMap;
const guide = await importDomistae({
  parse: (html) => new DOMParser().parseFromString(html, 'text/html') as unknown as Document,
  fetchPage,
  areaMap,
});
await writeFile('data/guides/domistae.json', JSON.stringify(guide, null, 1) + '\n');

for (const a of guide.acts) {
  const steps = a.sections.reduce((n, s) => n + s.items.filter((i) => i.kind === 'step').length, 0);
  console.log(`${a.short.padEnd(4)} ${a.title.padEnd(28)} ${String(a.sections.length).padStart(3)} zones ${String(steps).padStart(4)} steps`);
}
console.log(`patch ${guide.patch ?? '?'} · leagues: ${Object.keys(guide.leagues).join(', ') || 'none'}`);
