// Zone-name matching between the guide's headings and Client.txt scene names.
// "The Riverbank" (log) and "Riverbank" (guide) both become "riverbank".

export interface AreaMap {
  areas: Record<string, string>;
  aliases: Record<string, string>;
}

export function normalizeZone(s: string, aliases?: Record<string, string>): string {
  const n = s
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/['’`]/g, '')
    .replace(/[^a-z0-9]+/g, ' ')
    .trim()
    .replace(/^the /, '');
  return aliases?.[n] ?? n;
}

export function knownZones(map: AreaMap): Set<string> {
  return new Set(Object.values(map.areas).map((n) => normalizeZone(n, map.aliases)));
}

export function townZones(map: AreaMap): Set<string> {
  return new Set(
    Object.entries(map.areas)
      .filter(([id]) => /town/i.test(id))
      .map(([, n]) => normalizeZone(n, map.aliases)),
  );
}
