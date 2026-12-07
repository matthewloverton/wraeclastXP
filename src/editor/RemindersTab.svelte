<script lang="ts">
  import { newId } from '../lib/defaults.ts';
  import { renderMarkup } from '../lib/markup.ts';
  import type { RouteSection } from '../lib/route.ts';
  import type { Profile, ReminderKind } from '../lib/types.ts';
  import TriggerInput from './TriggerInput.svelte';

  let { profile = $bindable(), route }: { profile: Profile; route: RouteSection[] } = $props();

  const KINDS: { id: ReminderKind; label: string }[] = [
    { id: 'gear', label: 'Gear' },
    { id: 'vendor', label: 'Vendor' },
    { id: 'passive', label: 'Passives' },
    { id: 'tip', label: 'Tip' },
  ];

  function add() {
    profile.reminders.push({ id: newId('r'), kind: 'gear', trigger: { level: 1 }, text: '' });
  }
</script>

<div class="reminders">
  <div>
    <h2 class="section-title">Reminders</h2>
    <p class="hint">
      Gear breakpoints, vendor checks and passive milestones. Each one pops up in the overlay once you reach its
      level or zone, and stays until you dismiss it. Colour words with
      <code>[gem:Name]</code>, <code>[item:Name]</code>, <code>[boss:Name]</code>, <code>[loc:Name]</code> or
      <code>**bold**</code>.
    </p>
  </div>

  {#if profile.reminders.length === 0}
    <div class="callout">
      No reminders yet. Try one for a gear breakpoint, like "Buy a wand with +1 to level of spell skills at
      [npc:Renly]" at level 8.
    </div>
  {/if}

  {#each profile.reminders as r, i (r.id)}
    <section class="card reminder">
      <div class="row top">
        <select bind:value={r.kind} aria-label="Kind" class="kind">
          {#each KINDS as k (k.id)}<option value={k.id}>{k.label}</option>{/each}
        </select>
        <span class="at">at</span>
        <TriggerInput bind:trigger={r.trigger} {route} />
        <span class="grow"></span>
        <button class="btn ghost small" onclick={() => profile.reminders.splice(i, 1)}>Delete</button>
      </div>
      <textarea bind:value={r.text} rows="2" aria-label="Reminder text" placeholder="What to do"></textarea>
      {#if r.text.trim()}
        <div class="preview">{@html renderMarkup(r.text)}</div>
      {/if}
    </section>
  {/each}

  <button class="btn" onclick={add}>Add reminder</button>
</div>

<style>
  .reminders {
    display: grid;
    gap: 0.9rem;
    align-content: start;
  }
  .hint {
    margin: -0.3rem 0 0;
  }
  code {
    font-family: inherit;
    color: var(--bronze-hi);
  }
  .reminder {
    display: grid;
    gap: 0.6rem;
  }
  .kind {
    width: 8rem;
  }
  .at {
    color: var(--ash);
  }
  .preview {
    padding-left: 0.6rem;
    border-left: 2px solid var(--bronze-dim);
    color: var(--bone);
    line-height: 1.4;
  }
  .reminders > .btn {
    justify-self: start;
  }
</style>
