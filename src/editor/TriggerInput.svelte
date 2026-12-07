<script lang="ts">
  import type { RouteSection } from '../lib/route.ts';
  import type { Trigger } from '../lib/types.ts';

  let {
    trigger = $bindable(),
    route,
    disabled = false,
  }: { trigger: Trigger; route: RouteSection[]; disabled?: boolean } = $props();

  const mode = $derived('level' in trigger ? 'level' : 'section');
  const acts = $derived.by(() => {
    const out: { id: string; title: string; short: string; sections: RouteSection[] }[] = [];
    for (const s of route) {
      let a = out.find((x) => x.id === s.actId);
      if (!a) out.push((a = { id: s.actId, title: s.actTitle, short: s.actShort, sections: [] }));
      a.sections.push(s);
    }
    return out;
  });

  function setMode(m: 'level' | 'section') {
    if (m === mode) return;
    trigger = m === 'level' ? { level: 1 } : { section: route[0]?.id ?? '' };
  }
</script>

<div class="trigger">
  <div class="seg" role="group" aria-label="Starts at">
    <button class:on={mode === 'level'} onclick={() => setMode('level')} {disabled}>Level</button>
    <button class:on={mode === 'section'} onclick={() => setMode('section')} {disabled}>Zone</button>
  </div>
  {#if 'level' in trigger}
    <input
      type="number"
      min="1"
      max="100"
      value={trigger.level}
      {disabled}
      aria-label="Character level"
      oninput={(e) => (trigger = { level: Math.max(1, Math.min(100, Number(e.currentTarget.value) || 1)) })}
    />
  {:else}
    <select
      value={trigger.section}
      {disabled}
      aria-label="Zone"
      onchange={(e) => (trigger = { section: e.currentTarget.value })}
    >
      {#each acts as a (a.id)}
        <optgroup label="{a.short}  {a.title}">
          {#each a.sections as s (s.id)}
            <option value={s.id}>{s.name}{s.level ? `  (${s.level})` : ''}</option>
          {/each}
        </optgroup>
      {/each}
    </select>
  {/if}
</div>

<style>
  .trigger {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
  .trigger input {
    width: 5.5rem;
  }
  .trigger select {
    width: 17rem;
  }
  .seg {
    display: flex;
    flex: none;
  }
  .seg button {
    padding: 0.38rem 0.75rem;
    border: 1px solid #2c3744;
    background: transparent;
    color: var(--ash);
    cursor: pointer;
  }
  .seg button + button {
    border-left: 0;
  }
  .seg button:first-child {
    clip-path: polygon(0.4rem 0, 100% 0, 100% 100%, 0 100%, 0 0.4rem);
  }
  .seg button:last-child {
    clip-path: polygon(0 0, 100% 0, 100% calc(100% - 0.4rem), calc(100% - 0.4rem) 100%, 0 100%);
  }
  .seg button.on {
    border-color: var(--bronze);
    background: rgb(168 134 79 / 0.18);
    color: var(--bronze-hi);
  }
  .seg button:disabled {
    cursor: default;
  }
</style>
