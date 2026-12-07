<script lang="ts">
  import { CLASS_SUGGESTIONS, newId } from '../lib/defaults.ts';
  import type { RouteSection } from '../lib/route.ts';
  import type { Profile } from '../lib/types.ts';
  import TriggerInput from './TriggerInput.svelte';

  let { profile = $bindable(), route }: { profile: Profile; route: RouteSection[] } = $props();

  function addSetup() {
    const last = profile.gemSetups[profile.gemSetups.length - 1];
    const level = last && 'level' in last.trigger ? last.trigger.level + 4 : 1;
    profile.gemSetups.push({
      id: newId('g'),
      title: '',
      trigger: { level },
      groups: last ? structuredClone($state.snapshot(last.groups)) : [{ skill: '', supports: [] }],
    });
  }

  function move(i: number, d: number) {
    const a = profile.gemSetups;
    const j = i + d;
    if (j < 0 || j >= a.length) return;
    [a[i], a[j]] = [a[j], a[i]];
  }

  const parseList = (s: string) =>
    s
      .split(',')
      .map((x) => x.trim())
      .filter(Boolean);
</script>

<div class="build">
  <section class="card meta">
    <div class="grid">
      <label class="field"><span>Profile name</span><input bind:value={profile.name} /></label>
      <label class="field">
        <span>Class</span>
        <input bind:value={profile.className} list="classes" placeholder="Monk" />
        <datalist id="classes">
          {#each CLASS_SUGGESTIONS as c (c)}<option value={c}></option>{/each}
        </datalist>
      </label>
      <label class="field"><span>Ascendancy</span><input bind:value={profile.ascendancy} placeholder="Invoker" /></label>
    </div>
    <label class="field">
      <span>Notes for this build</span>
      <textarea bind:value={profile.description} rows="2" placeholder="Where the build comes from, what to prioritise..."></textarea>
    </label>
  </section>

  <div class="head">
    <h2 class="section-title">Gem setups</h2>
    <p class="hint">
      The overlay shows the latest setup you've reached, plus when the next one starts. Order them from
      earliest to latest.
    </p>
  </div>

  {#if profile.gemSetups.length === 0}
    <div class="callout">
      No gem setups yet. Add the skills and supports you want at each point of the campaign, for example your
      level 1 opener, the swap at level 12 and the act 3 setup.
    </div>
  {/if}

  {#each profile.gemSetups as setup, i (setup.id)}
    <section class="card setup">
      <div class="setup-head">
        <span class="seq">{i + 1}</span>
        <input class="title" bind:value={setup.title} placeholder="Setup name, e.g. Early Ice Strike" aria-label="Setup name" />
        <span class="starts">Starts at</span>
        <TriggerInput bind:trigger={setup.trigger} {route} />
        <div class="row tools">
          <button class="btn ghost small" onclick={() => move(i, -1)} disabled={i === 0} aria-label="Move up">Up</button>
          <button class="btn ghost small" onclick={() => move(i, 1)} disabled={i === profile.gemSetups.length - 1} aria-label="Move down">Down</button>
          <button class="btn ghost small" onclick={() => profile.gemSetups.splice(i, 1)}>Delete</button>
        </div>
      </div>

      <div class="groups">
        <div class="ghead"><span>Skill</span><span>Supports, comma separated</span><span>Note</span><span></span></div>
        {#each setup.groups as g, gi (gi)}
          <div class="group">
            <input bind:value={g.skill} placeholder="Skill gem" aria-label="Skill gem" />
            <input
              value={g.supports.join(', ')}
              placeholder="Support, Support"
              aria-label="Supports"
              onchange={(e) => (g.supports = parseList(e.currentTarget.value))}
            />
            <input bind:value={g.note} placeholder="Optional" aria-label="Note" />
            <button class="btn ghost small" onclick={() => setup.groups.splice(gi, 1)} aria-label="Remove skill">Remove</button>
          </div>
        {/each}
        <button class="link add" onclick={() => setup.groups.push({ skill: '', supports: [] })}>Add skill</button>
      </div>
    </section>
  {/each}

  <button class="btn" onclick={addSetup}>Add gem setup</button>
</div>

<style>
  .build {
    display: grid;
    gap: 0.9rem;
    align-content: start;
  }
  .meta {
    display: grid;
    gap: 0.8rem;
  }
  .grid {
    display: grid;
    grid-template-columns: 2fr 1fr 1fr;
    gap: 0.8rem;
  }
  .head {
    margin-top: 0.4rem;
  }
  .head .hint {
    margin: -0.3rem 0 0;
  }
  .setup {
    display: grid;
    gap: 0.7rem;
  }
  .setup-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem;
  }
  .seq {
    display: grid;
    place-items: center;
    width: 1.6rem;
    height: 1.6rem;
    font-family: var(--font-display);
    color: var(--bronze-hi);
    position: relative;
  }
  .seq::before {
    content: '';
    position: absolute;
    inset: 0.2rem;
    transform: rotate(45deg);
    border: 1px solid var(--bronze);
  }
  .title {
    flex: 1;
    min-width: 12rem;
    font-family: var(--font-display);
    font-size: 1.05rem;
  }
  .starts {
    color: var(--ash);
    font-size: 0.9rem;
  }
  .tools {
    gap: 0.2rem;
  }
  .groups {
    display: grid;
    gap: 0.35rem;
  }
  .ghead,
  .group {
    display: grid;
    grid-template-columns: 1fr 2fr 1fr 5.5rem;
    gap: 0.5rem;
    align-items: center;
  }
  .ghead {
    font-size: 0.85rem;
    color: var(--ash);
  }
  .group input:first-child {
    color: var(--gem);
    font-weight: 600;
  }
  .add {
    justify-self: start;
    margin-top: 0.2rem;
  }
  .build > .btn {
    justify-self: start;
  }
</style>
