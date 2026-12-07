// Renders the guide/profile mini-markup to HTML. Input is escaped first, so the
// only tags that can come out are the ones produced here.

const ESC: Record<string, string> = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };

export function escapeHtml(s: string): string {
  return s.replace(/[&<>"']/g, (c) => ESC[c]);
}

const INLINE = new Set(['boss', 'npc', 'loc', 'item', 'gem']);
const CHIP = new Set(['rgem', 'reward', 'perm', 'opt', 'craft', 'asc', 'map']);

export function renderMarkup(src: string): string {
  let s = escapeHtml(src);
  s = s.replace(/\[([a-z]+):([^\]]+)\]/g, (m, kind: string, text: string) => {
    if (INLINE.has(kind)) return `<span class="t-${kind}">${text}</span>`;
    if (CHIP.has(kind)) return `<span class="chip chip-${kind}">${text}</span>`;
    return m;
  });
  s = s.replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>');
  s = s.replace(/(^|[^*])\*([^*\s][^*]*?)\*(?!\*)/g, '$1<em>$2</em>');
  return s;
}

/** Markup with tokens reduced to their text, for search and compact labels. */
export function plainText(src: string): string {
  return src.replace(/\[[a-z]+:([^\]]+)\]/g, '$1').replace(/\*+/g, '');
}
