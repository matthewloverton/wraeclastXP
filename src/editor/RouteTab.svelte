<script lang="ts">
  import { newId } from '../lib/defaults.ts';
  import { renderMarkup } from '../lib/markup.ts';
  import type { RouteSection, RouteStep } from '../lib/route.ts';
  import type { Profile } from '../lib/types.ts';

  let {
    profile = $bindable(),
    route,
    editable,
    current,
    onGoto,
  }: {
    profile: Profile;
    route: RouteSection[];
    editable: boolean;
    current: string;
    onGoto: (id: string) => void;
  } = $props();

  const acts = $derived.by(() => {
    const out: { id: string; short: string; title: string }[] = [];
    for (const s of route) if (!out.some((a) => a.id === s.actId)) out.push({ id: s.actId, short: s.actShort, title: s.actTitle });
    return out;
  });
  let act = $state('');
  $effect(() => {
    if (!act && route.length) act = route.find((s) => s.id === current)?.actId ?? route[0].actId;
  });
  const sections = $derived(route.filter((s) => s.actId === act));

  let editing = $state<string | null>(null);
  let draft = $state('');

  function edit(id: string, text: string) {
    editing = id;
    draft = text;
  }

  function saveGuideStep(step: RouteStep) {
    const t = draft.trim();
    if (t) profile.editedSteps[step.id] = t;
    editing = null;
  }

  function revert(step: RouteStep) {
    delete profile.editedSteps[step.id];
  }

  function toggleHidden(id: string) {
    const i = profile.hiddenSteps.indexOf(id);
    if (i >= 0) profile.hiddenSteps.splice(i, 1);
    else profile.hiddenSteps.push(id);
  }

  /** Add a step after a guide step (or at the top), or right after one of your own steps. */
  function addStep(sectionId: string, afterGuide: string, afterOwn?: string) {
    const list = (profile.addedSteps[sectionId] ??= []);
    const step = { id: newId('p'), text: '', after: afterGuide };
    let at = list.length;
    if (afterOwn) {
      const k = list.findIndex((s) => s.id === afterOwn);
      if (k >= 0) {
        step.after = list[k].after ?? '';
        at = k + 1;
      }
    }
    list.splice(at, 0, step);
    edit(step.id, '');
  }

  function saveOwn(sectionId: string, id: string) {
    const list = profile.addedSteps[sectionId] ?? [];
    const s = list.find((x) => x.id === id);
    if (!s) return;
    const t = draft.trim();
    if (t) s.text = t;
    else removeOwn(sectionId, id);
    editing = null;
  }

  function removeOwn(sectionId: string, id: string) {
    const list = profile.addedSteps[sectionId] ?? [];
    const k = list.findIndex((x) => x.id === id);
    if (k >= 0) list.splice(k, 1);
    if (!list.length) delete profile.addedSteps[sectionId];
  }

  function cancelOwn(sectionId: string, id: string) {
    const s = (profile.addedSteps[sectionId] ?? []).find((x) => x.id === id);
    if (s && !s.text.trim()) removeOwn(sectionId, id);
    editing = null;
  }

  function addNote(sectionId: string) {
    (profile.sectionNotes[sectionId] ??= []).push('');
  }

  function removeNote(sectionId: string, i: number) {
    const list = profile.sectionNotes[sectionId] ?? [];
    list.splice(i, 1);
    if (!list.length) delete profile.sectionNotes[sectionId];
  }

  function keys(e: KeyboardEvent, save: () => void, cancel: () => void) {
    if (e.key === 'Enter') {
      e.preventDefault();
      save();
    } else if (e.key === 'Escape') {
      cancel();
    }
  }

  /** The guide step a profile step hangs off, so "add after" keeps order. */
  function anchorOf(it: RouteStep, items: RouteSection['items']): string {
    if (it.source === 'guide') return it.id;
    for (let i = items.indexOf(it); i >= 0; i--) {
      const x = items[i];
      if (x.kind === 'step' && x.source === 'guide') return x.id;
    }
    return '';
  }
</script>

<div class="route">
  <nav class="acts" aria-label="Acts">
    {#each acts as a (a.id)}
      <button class:on={a.id === act} onclick={() => (act = a.id)} title={a.title}>{a.short}</button>
    {/each}
    <span class="act-title">{acts.find((a) => a.id === act)?.title}</span>
  </nav>

  {#if !editable}
    <p class="callout">
      This is Domistae's route as published. Create a profile from it to hide steps, reword them, or add your own
      steps and zone notes.
    </p>
  {/if}

  {#each sections as s (s.id)}
    <section class="sec" class:current={s.id === current}>
      <header>
        <h3>{s.name}</h3>
        {#if s.level}<span class="lvl">Lvl {s.level}</span>{/if}
        <span class="grow"></span>
        {#if s.id === current}
          <span class="here">Current zone</span>
        {:else}
          <button class="link" onclick={() => onGoto(s.id)}>Set as current zone</button>
        {/if}
        {#if editable}
          <button class="link" onclick={() => addNote(s.id)}>Add note</button>
          <button class="link" onclick={() => addStep(s.id, '')}>Add step at top</button>
        {/if}
      </header>

      {#if editable}
        {#each profile.sectionNotes[s.id] ?? [] as _, i (i)}
          <div class="mynote">
            <textarea
              bind:value={profile.sectionNotes[s.id][i]}
              rows="2"
              placeholder="Your note for this zone"
              aria-label="Zone note"
            ></textarea>
            <button class="btn ghost small" onclick={() => removeNote(s.id, i)}>Delete</button>
          </div>
        {/each}
      {/if}

      <ul>
        {#each s.items as it, i (it.kind === 'step' ? it.id : `n${i}`)}
          {#if it.kind === 'note'}
            {#if it.type !== 'profile'}
              <li class="gnote">{@html renderMarkup(it.text)}</li>
            {/if}
          {:else}
            <li class="step" class:hidden={it.hidden} class:opt={it.optional} class:own={it.source === 'profile'} class:edited={it.edited}>
              <span class="node"></span>
              {#if editing === it.id}
                <input
                  class="grow"
                  bind:value={draft}
                  aria-label="Step text"
                  placeholder="What to do here"
                  onkeydown={(e) =>
                    keys(
                      e,
                      () => (it.source === 'guide' ? saveGuideStep(it) : saveOwn(s.id, it.id)),
                      () => (it.source === 'guide' ? (editing = null) : cancelOwn(s.id, it.id)),
                    )}
                />
                <button class="btn small primary" onclick={() => (it.source === 'guide' ? saveGuideStep(it) : saveOwn(s.id, it.id))}>Save</button>
                <button class="btn small ghost" onclick={() => (it.source === 'guide' ? (editing = null) : cancelOwn(s.id, it.id))}>Cancel</button>
              {:else}
                <span class="text">
                  {@html renderMarkup(it.text)}
                  {#if it.source === 'profile'}<span class="tag">yours</span>{/if}
                  {#if it.edited}<span class="tag">reworded</span>{/if}
                  {#if it.hidden}<span class="tag">hidden</span>{/if}
                </span>
                {#if editable}
                  <span class="actions">
                    <button class="link" onclick={() => edit(it.id, it.text)}>Edit</button>
                    {#if it.source === 'guide'}
                      {#if it.edited}<button class="link" onclick={() => revert(it)}>Revert</button>{/if}
                      <button class="link" onclick={() => toggleHidden(it.id)}>{it.hidden ? 'Show' : 'Hide'}</button>
                    {:else}
                      <button class="link" onclick={() => removeOwn(s.id, it.id)}>Delete</button>
                    {/if}
                    <button
                      class="link"
                      onclick={() => addStep(s.id, anchorOf(it, s.items), it.source === 'profile' ? it.id : undefined)}
                    >Add after</button>
                  </span>
                {/if}
              {/if}
            </li>
          {/if}
        {/each}
      </ul>
    </section>
  {/each}
</div>

<style>
  .route {
    display: grid;
    gap: 0.8rem;
    align-content: start;
  }
  .acts {
    position: sticky;
    top: -1.2rem;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.4rem 0;
    background: var(--slate-deep);
  }
  .acts button {
    min-width: 2.6rem;
    padding: 0.3rem 0.6rem;
    border: 1px solid #2c3744;
    background: transparent;
    color: var(--ash);
    font-family: var(--font-display);
    cursor: pointer;
    clip-path: polygon(0.35rem 0, 100% 0, calc(100% - 0.35rem) 100%, 0 100%);
  }
  .acts button.on {
    border-color: var(--bronze);
    background: rgb(168 134 79 / 0.18);
    color: var(--bronze-hi);
  }
  .act-title {
    margin-left: 0.6rem;
    font-family: var(--font-display);
    color: var(--ash);
  }
  .callout {
    margin: 0;
  }
  .sec {
    padding: 0.7rem 0.9rem 0.6rem;
    background: #121820;
    border-left: 2px solid #232d39;
  }
  .sec.current {
    border-left-color: var(--bronze-hi);
    background: #161e28;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 0.8rem;
    margin-bottom: 0.35rem;
  }
  h3 {
    margin: 0;
    font-family: var(--font-display);
    font-weight: 400;
    font-size: 1.12rem;
    color: #efe6d2;
  }
  .lvl {
    color: var(--ash);
    font-size: 0.9rem;
  }
  .here {
    color: var(--bronze-hi);
    font-size: 0.9rem;
  }
  header .link {
    font-size: 0.9rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    line-height: 1.4;
  }
  .gnote {
    margin: 0.15rem 0 0.25rem 1.6rem;
    padding-left: 0.6rem;
    border-left: 2px solid #2a3440;
    color: var(--ash);
    font-size: 0.9rem;
  }
  .step {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.2rem 0.3rem;
  }
  .step:hover {
    background: rgb(220 183 122 / 0.05);
  }
  .node {
    flex: none;
    width: 0.5rem;
    height: 0.5rem;
    margin: 0 0.3rem;
    transform: rotate(45deg);
    border: 1px solid var(--bronze);
  }
  .step.opt .node {
    border-style: dashed;
    border-color: var(--ash);
  }
  .step.own .node {
    border-color: #b7c4d9;
    background: rgb(183 196 217 / 0.2);
  }
  .step.hidden .text {
    opacity: 0.4;
    text-decoration: line-through;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .tag {
    margin-left: 0.4rem;
    font-size: 0.8rem;
    font-style: italic;
    color: #b7c4d9;
  }
  .actions {
    display: flex;
    gap: 0.7rem;
    opacity: 0;
    font-size: 0.88rem;
  }
  .step:hover .actions,
  .step:focus-within .actions {
    opacity: 1;
  }
  .mynote {
    display: flex;
    gap: 0.5rem;
    align-items: start;
    margin: 0.2rem 0 0.4rem;
  }
  .mynote textarea {
    border-left: 2px solid #b7c4d9;
  }
</style>
