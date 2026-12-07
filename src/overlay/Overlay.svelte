<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';
  import { api, areaMap, loadGuide, on } from '../lib/api.ts';
  import { DEFAULT_PROFILE, emptyProgress, uiOf } from '../lib/defaults.ts';
  import { renderMarkup } from '../lib/markup.ts';
  import {
    buildRoute,
    describeTrigger,
    matchSection,
    triggerMet,
    xpMultiplier,
    type RouteItem,
    type RouteStep,
  } from '../lib/route.ts';
  import type { GameState, Guide, OverlayState, Profile, Progress, ReminderKind, Settings } from '../lib/types.ts';

  const win = getCurrentWindow();
  const BASE_WIDTH = 340;

  let guide = $state<Guide | null>(null);
  let profiles = $state<Profile[]>([]);
  let settings = $state<Settings | null>(null);
  let progress = $state<Progress>(emptyProgress());
  let game = $state<GameState | null>(null);
  let ov = $state<OverlayState>({
    visible: true,
    focus: 'game',
    inventoryOpen: false,
    userHidden: false,
    clickThrough: false,
  });
  let loaded = $state(false);
  let root = $state<HTMLElement>();
  let list = $state<HTMLElement>();

  const ui = $derived(uiOf(settings));
  const profile = $derived(profiles.find((p) => p.id === ui.activeProfile) ?? DEFAULT_PROFILE);
  const route = $derived(guide ? buildRoute(guide, profile) : []);
  const indexById = $derived(new Map(route.map((s) => [s.id, s.index])));
  const index = $derived(Math.min(indexById.get(progress.section) ?? 0, Math.max(route.length - 1, 0)));
  const section = $derived(route[index]);
  const next = $derived(route[index + 1]);

  function shown(it: RouteItem, includeDone: boolean): boolean {
    if (it.league && !ui.showLeague) return false;
    if (it.kind === 'note') {
      if (it.type === 'cue') return ui.showCues;
      if (it.type === 'change') return ui.showPatchNotes;
      return true;
    }
    if (it.optional && !ui.showOptional) return false;
    if (!includeDone && progress.done[it.id] && !ui.showDone) return false;
    return true;
  }

  const isStep = (i: RouteItem): i is RouteStep => i.kind === 'step';
  const items = $derived(section ? section.items.filter((i) => shown(i, false)) : []);
  const sectionSteps = $derived(section ? section.items.filter((i) => shown(i, true)).filter(isStep) : []);
  const currentStep = $derived(sectionSteps.find((s) => !progress.done[s.id])?.id ?? null);

  const actSteps = $derived(
    route
      .filter((s) => s.actId === section?.actId)
      .flatMap((s) => s.items.filter(isStep).filter((i) => !i.optional && (!i.league || ui.showLeague))),
  );
  const actDone = $derived(actSteps.filter((s) => progress.done[s.id]).length);

  const charLevel = $derived(game?.character?.level ?? null);
  // Towns and hideouts are generated at odd levels and give no XP: no readout there.
  const areaLevel = $derived(
    game?.fresh && game.area && !/town|hideout/i.test(game.area.id) ? game.area.level : null,
  );
  const xp = $derived(charLevel && areaLevel ? xpMultiplier(charLevel, areaLevel) : null);
  const xpClass = $derived(xp == null ? '' : xp >= 0.99 ? 'ok' : xp >= 0.8 ? 'meh' : 'bad');

  const setups = $derived(profile.gemSetups);
  const activeSetup = $derived.by(() => {
    let a = -1;
    setups.forEach((s, i) => {
      if (triggerMet(s.trigger, charLevel, index, indexById)) a = i;
    });
    return a;
  });
  const nextSetup = $derived(setups[activeSetup + 1] ?? null);
  const reminders = $derived(
    profile.reminders.filter(
      (r) => triggerMet(r.trigger, charLevel, index, indexById) && !progress.dismissed[r.id],
    ),
  );
  const showBuild = $derived(setups.length > 0 || reminders.length > 0);
  const logProblem = $derived(game ? !!game.log.error || !game.log.path : false);

  const KIND_LABEL: Record<ReminderKind, string> = {
    gear: 'Gear',
    tip: 'Tip',
    vendor: 'Vendor',
    passive: 'Passives',
  };

  function goTo(i: number) {
    const s = route[Math.max(0, Math.min(route.length - 1, i))];
    if (s && s.id !== progress.section) progress.section = s.id;
  }

  function toggle(id: string) {
    if (progress.done[id]) delete progress.done[id];
    else progress.done[id] = true;
  }

  function stepDone() {
    const s = sectionSteps.find((x) => !progress.done[x.id]);
    if (s) progress.done[s.id] = true;
    else goTo(index + 1);
  }

  function stepUndo() {
    const done = sectionSteps.filter((x) => progress.done[x.id]);
    const last = done[done.length - 1];
    if (last) delete progress.done[last.id];
  }

  function onArea(name: string) {
    if (!ui.autoAdvance || !route.length) return;
    const i = matchSection(route, index, name, areaMap.aliases);
    if (i >= 0) goTo(i);
  }

  // Only a drag the user started saves a position (not "reset position").
  let dragging = false;
  function drag(e: MouseEvent) {
    if (e.button !== 0 || (e.target as HTMLElement).closest('button')) return;
    dragging = true;
    void win.startDragging();
  }

  // Persist progress shortly after it settles.
  let saveTimer: number | undefined;
  $effect(() => {
    const snapshot = JSON.stringify(progress);
    if (!loaded) return;
    clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => void api.saveProgress(JSON.parse(snapshot)), 300);
  });

  $effect(() => {
    const el = document.documentElement;
    el.style.setProperty('--scale', String(ui.scale));
    el.style.setProperty('--bg-alpha', String(ui.opacity));
  });

  // Keep the current step in view as the route moves.
  $effect(() => {
    void currentStep;
    void section?.id;
    void tick().then(() => list?.querySelector('.current')?.scrollIntoView({ block: 'nearest' }));
  });

  // The window is sized to its content so empty space never blocks game clicks.
  async function fit() {
    if (!root) return;
    const r = root.getBoundingClientRect();
    await win.setSize(new LogicalSize(Math.ceil(r.width), Math.max(Math.ceil(r.height), 1)));
  }

  onMount(() => {
    const ro = new ResizeObserver(() => void fit());
    if (root) ro.observe(root);

    let moveTimer: number | undefined;
    const unMoved = win.onMoved(({ payload }) => {
      if (!dragging) return;
      clearTimeout(moveTimer);
      moveTimer = window.setTimeout(() => {
        dragging = false;
        void api.saveOverlayPosition(payload.x, payload.y);
      }, 400);
    });

    const subs = [
      on('game:area', (a) => {
        if (game) game = { ...game, area: a, fresh: true };
        onArea(a.name);
      }),
      on('game:level', (c) => {
        if (game) game = { ...game, character: c };
      }),
      on('game:snapshot', (g) => {
        game = { ...g, log: game?.log ?? g.log };
        if (g.fresh && g.area) onArea(g.area.name);
      }),
      on('game:log', (st) => {
        if (game) game = { ...game, log: st };
      }),
      on('overlay:state', (s) => (ov = s)),
      on('settings:changed', (s) => (settings = s)),
      on('profiles:changed', async () => (profiles = await api.listProfiles())),
      on('guide:changed', async () => (guide = (await loadGuide()).guide)),
      on('progress:reset', () => (progress = { ...emptyProgress(), section: route[0]?.id ?? '' })),
      on('progress:goto', (id) => {
        if (indexById.has(id)) progress.section = id;
      }),
      on('hotkey', (action) => {
        if (action === 'nextZone') goTo(index + 1);
        else if (action === 'prevZone') goTo(index - 1);
        else if (action === 'stepDone') stepDone();
        else if (action === 'stepUndo') stepUndo();
      }),
    ];

    void (async () => {
      const [g, ps, s, pr, gs, os] = await Promise.all([
        loadGuide(),
        api.listProfiles(),
        api.getSettings(),
        api.getProgress(),
        api.getGameState(),
        api.getOverlayState(),
      ]);
      guide = g.guide;
      profiles = ps;
      settings = s;
      progress = pr && typeof pr === 'object' && 'done' in pr ? { ...emptyProgress(), ...pr } : emptyProgress();
      game = gs;
      ov = os;
      loaded = true;
      if (gs.fresh && gs.area) onArea(gs.area.name);
    })();

    return () => {
      ro.disconnect();
      void unMoved.then((f) => f());
      for (const s of subs) void s.then((f) => f());
    };
  });
</script>

<div
  class="overlay"
  class:hidden={!ov.visible}
  class:locked={ov.clickThrough}
  bind:this={root}
  style:width="{BASE_WIDTH * ui.scale}px"
>
  {#if section}
    <section class="frame">
      <div class="panel">
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <header class="head" onmousedown={drag}>
          <div class="act" class:long={section.actShort.length > 2} title={section.actTitle}>
            <span>{section.actShort}</span>
          </div>
          {#key section.id}
            <div class="zone">
              <h1>{section.name}</h1>
              <div class="meta">
                {#if section.level}<span class="range">{section.town ? 'Town' : `Area ${section.level}`}</span>{/if}
                {#if charLevel}
                  <span class="xp {xpClass}">
                    <span>You {charLevel}</span>
                    {#if xp != null && xp < 0.99}
                      <span class="pen" title="Area level {areaLevel}">−{Math.round((1 - xp) * 100)}% xp</span>
                    {/if}
                  </span>
                {/if}
              </div>
            </div>
          {/key}
          <div class="controls">
            <button class="nav prev" onclick={() => goTo(index - 1)} disabled={index === 0} aria-label="Previous zone"></button>
            <button class="nav next" onclick={() => goTo(index + 1)} disabled={index >= route.length - 1} aria-label="Next zone"></button>
            <button class="menu" onclick={() => api.openEditor()} aria-label="Profiles and settings"></button>
          </div>
          <div class="act-progress" style:--p={actSteps.length ? actDone / actSteps.length : 0}></div>
        </header>

        <ol class="steps" bind:this={list} style:max-height="{ui.maxHeight * ui.scale}px">
          {#each items as it, i (it.kind === 'step' ? it.id : `note-${i}`)}
            {#if it.kind === 'step'}
              <li
                class="step"
                class:done={progress.done[it.id]}
                class:current={it.id === currentStep}
                class:opt={it.optional}
                class:league={!!it.league}
                class:mine={it.source === 'profile' || it.edited}
              >
                <button
                  class="node"
                  onclick={() => toggle(it.id)}
                  aria-label={progress.done[it.id] ? 'Mark as not done' : 'Mark as done'}
                ></button>
                <span class="text">{@html renderMarkup(it.text)}</span>
              </li>
            {:else}
              <li class="note note-{it.type}">
                {#if it.label}<span class="label">{it.label}</span>{/if}
                <span class="text">{@html renderMarkup(it.text)}</span>
              </li>
            {/if}
          {/each}
        </ol>

        {#if logProblem}
          <button class="logwarn" onclick={() => api.openEditor('settings')}>
            Can't read Client.txt, so zones won't advance on their own. Set its location in settings.
          </button>
        {/if}

        <footer class="foot">
          {#if next}
            <span class="next">Next <b>{next.name}</b>{#if next.level}<i>{next.level}</i>{/if}</span>
          {:else}
            <span class="next">End of the guide</span>
          {/if}
          <span class="count" title="Required steps done in this act">{actDone}/{actSteps.length}</span>
        </footer>
      </div>
    </section>

    {#if showBuild}
      <section class="frame build">
        <div class="panel">
          {#if activeSetup >= 0}
            {@const s = setups[activeSetup]}
            <div class="setup-title">{s.title || 'Gem setup'}</div>
            <ul class="groups">
              {#each s.groups as g, gi (gi)}
                <li>
                  <span class="skill">{g.skill}</span>
                  {#each g.supports.filter(Boolean) as sup, si (si)}<span class="sup">{sup}</span>{/each}
                  {#if g.note}<span class="gnote">{g.note}</span>{/if}
                </li>
              {/each}
            </ul>
          {/if}
          {#if nextSetup}
            <div class="upcoming">
              {nextSetup.title || 'Next setup'} at {describeTrigger(nextSetup.trigger, route)}
            </div>
          {/if}
          {#each reminders as r (r.id)}
            <div class="reminder kind-{r.kind}">
              <span class="text"><span class="kind">{KIND_LABEL[r.kind]}</span>{@html renderMarkup(r.text)}</span>
              <button class="dismiss" onclick={() => (progress.dismissed[r.id] = true)} aria-label="Dismiss reminder"></button>
            </div>
          {/each}
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  :global(html),
  :global(body.overlay-body) {
    background: transparent;
    overflow: hidden;
  }

  .overlay {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    user-select: none;
    transition: opacity 90ms linear;
    /* Keeps text readable when the background is turned down over bright ground. */
    text-shadow:
      0 1px 2px rgb(0 0 0 / 0.85),
      0 0 6px rgb(0 0 0 / 0.45);
  }
  .overlay.hidden {
    opacity: 0;
  }

  /* Cut corners. The slate fill follows the opacity setting on its own; the
     bronze hairline is a separate 1px ring (even-odd polygon) drawn on top, so
     turning the background down never reveals bronze underneath. The inner cut
     is 0.586px smaller so the diagonal edge stays 1px thick. */
  .frame {
    --c: var(--cut);
    --ci: calc(var(--c) - 0.586px);
    position: relative;
    padding: 1px;
    background: rgb(var(--slate) / var(--bg-alpha, 0.6));
    clip-path: polygon(var(--c) 0, 100% 0, 100% calc(100% - var(--c)), calc(100% - var(--c)) 100%, 0 100%, 0 var(--c));
  }
  .frame::after {
    content: '';
    position: absolute;
    inset: 0;
    z-index: 2;
    pointer-events: none;
    background: linear-gradient(165deg, rgb(226 192 134 / 0.95), rgb(168 134 79 / 0.8) 40%, rgb(168 134 79 / 0.6));
    clip-path: polygon(
      evenodd,
      var(--c) 0, 100% 0, 100% calc(100% - var(--c)), calc(100% - var(--c)) 100%, 0 100%, 0 var(--c), var(--c) 0,
      calc(1px + var(--ci)) 1px, calc(100% - 1px) 1px, calc(100% - 1px) calc(100% - 1px - var(--ci)),
      calc(100% - 1px - var(--ci)) calc(100% - 1px), 1px calc(100% - 1px), 1px calc(1px + var(--ci)),
      calc(1px + var(--ci)) 1px
    );
  }

  /* ---------- header ---------- */
  .head {
    position: relative;
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 0.6rem;
    padding: 0.55rem 0.6rem 0.6rem 0.65rem;
    background: linear-gradient(
      180deg,
      rgb(28 38 51 / calc(var(--bg-alpha, 0.6) * 0.75)),
      rgb(28 38 51 / calc(var(--bg-alpha, 0.6) * 0.2))
    );
    cursor: grab;
  }
  .locked .head {
    cursor: default;
  }
  .act {
    position: relative;
    display: grid;
    place-items: center;
    width: 2.2rem;
    height: 2.2rem;
  }
  .act::before {
    content: '';
    position: absolute;
    inset: 0.32rem;
    transform: rotate(45deg);
    border: 1px solid var(--bronze);
    background: var(--slate-deep);
    box-shadow: inset 0 0 0 2px rgb(14 19 25), inset 0 0 0 3px rgb(168 134 79 / 0.35);
  }
  .act span {
    position: relative;
    font-family: var(--font-display);
    font-size: 0.95rem;
    line-height: 1;
    color: var(--bronze-hi);
  }
  .act.long span {
    font-size: 0.72rem;
  }
  .zone {
    min-width: 0;
    animation: cut-in 220ms cubic-bezier(0.2, 0.7, 0.2, 1);
  }
  @keyframes cut-in {
    from {
      clip-path: polygon(0 0, 0 0, 0 100%, 0 100%);
      transform: translateX(-0.25rem);
    }
    to {
      clip-path: polygon(0 0, 120% 0, 100% 100%, 0 100%);
      transform: none;
    }
  }
  h1 {
    margin: 0;
    font-family: var(--font-display);
    font-weight: 400;
    font-size: 1.38rem;
    line-height: 1.12;
    letter-spacing: 0.01em;
    color: #f0e7d3;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 0.15rem 0.75rem;
    margin-top: 0.12rem;
    font-size: 0.85rem;
    color: var(--ash);
  }
  .xp {
    display: inline-flex;
    gap: 0.4rem;
    color: var(--bone);
  }
  .xp .pen {
    color: var(--warn);
    font-weight: 600;
  }
  .xp.bad .pen {
    color: var(--boss);
  }
  .act-progress {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 1px;
    background: rgb(168 134 79 / 0.45);
  }
  .act-progress::after {
    content: '';
    position: absolute;
    inset: 0 auto 0 0;
    width: calc(var(--p) * 100%);
    background: var(--bronze-hi);
    transition: width 200ms ease-out;
  }

  .controls {
    display: flex;
    gap: 0.1rem;
    align-self: start;
    opacity: 0;
    transition: opacity 120ms linear;
  }
  .overlay:not(.locked):hover .controls {
    opacity: 1;
  }
  .controls button {
    position: relative;
    width: 1.45rem;
    height: 1.45rem;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--bronze);
    cursor: pointer;
  }
  .controls button:hover:not(:disabled) {
    color: var(--bronze-hi);
    background: rgb(220 183 122 / 0.1);
  }
  .controls button:disabled {
    opacity: 0.3;
    cursor: default;
  }
  .nav::before {
    content: '';
    position: absolute;
    left: 50%;
    top: 50%;
    width: 0.42rem;
    height: 0.42rem;
    border-left: 1.5px solid currentColor;
    border-bottom: 1.5px solid currentColor;
  }
  .nav.prev::before {
    transform: translate(-30%, -50%) rotate(45deg);
  }
  .nav.next::before {
    transform: translate(-70%, -50%) rotate(-135deg);
  }
  .menu::before,
  .menu::after {
    content: '';
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%) rotate(45deg);
  }
  .menu::before {
    width: 0.62rem;
    height: 0.62rem;
    border: 1.5px solid currentColor;
  }
  .menu::after {
    width: 0.2rem;
    height: 0.2rem;
    background: currentColor;
  }

  /* ---------- steps: a spine of diamonds that fill as you go ---------- */
  .steps {
    list-style: none;
    margin: 0;
    padding: 0.45rem 0.7rem 0.5rem 0.5rem;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--bronze-dim) transparent;
  }
  .step,
  .note {
    position: relative;
  }
  .step::before,
  .note::before {
    content: '';
    position: absolute;
    left: 0.675rem;
    top: 0;
    bottom: 0;
    width: 1px;
    background: rgb(168 134 79 / 0.5);
  }
  .steps > :first-child::before {
    top: 0.85rem;
  }
  .steps > :last-child::before {
    bottom: calc(100% - 0.85rem);
  }
  .step {
    display: grid;
    grid-template-columns: 1.35rem 1fr;
    align-items: start;
    padding: 0.18rem 0.2rem 0.18rem 0;
    font-size: 1rem;
    line-height: 1.32;
  }
  .node {
    position: relative;
    height: 1.32rem;
    padding: 0;
    border: 0;
    background: transparent;
    cursor: pointer;
  }
  .locked .node {
    cursor: default;
  }
  .node::before {
    content: '';
    position: absolute;
    left: 0.675rem;
    top: 50%;
    width: 0.52rem;
    height: 0.52rem;
    transform: translate(-50%, -50%) rotate(45deg);
    border: 1px solid var(--bronze);
    background: var(--slate-deep);
    transition:
      background 120ms linear,
      box-shadow 120ms linear;
  }
  .node:hover::before {
    border-color: var(--bronze-hi);
  }
  .text {
    min-width: 0;
  }

  .step.current {
    background: linear-gradient(90deg, rgb(220 183 122 / 0.11), transparent 75%);
  }
  .step.current .node::before {
    background: var(--bronze-hi);
    border-color: var(--bronze-hi);
    box-shadow:
      0 0 0 3px rgb(220 183 122 / 0.16),
      0 0 10px rgb(220 183 122 / 0.5);
  }
  .step.current .text {
    color: #f4ecdb;
  }
  .step.done .node::before {
    background: var(--bronze-dim);
    border-color: var(--bronze-dim);
  }
  .step.done .text {
    opacity: 0.42;
  }
  .step.opt:not(.done) .node::before {
    border-style: dashed;
    border-color: var(--ash);
  }
  .step.opt .text {
    color: var(--ash);
  }
  .step.league:not(.done) .node::before {
    border-color: var(--league);
  }
  .step.mine:not(.done):not(.current) .node::before {
    border-color: #b7c4d9;
  }

  .note {
    padding: 0.12rem 0.2rem 0.3rem 1.35rem;
    font-size: 0.9rem;
    line-height: 1.3;
    color: var(--ash);
    --nc: var(--bronze-dim);
  }
  .note .text,
  .note .label {
    display: block;
    padding-left: 0.55rem;
    border-left: 2px solid var(--nc);
  }
  .note .label {
    padding-top: 0.05rem;
    font-size: 0.8rem;
    font-style: italic;
    color: var(--nc);
  }
  .note-cue {
    --nc: var(--loc);
  }
  .note-warn {
    --nc: var(--warn);
    color: #d8c6b4;
  }
  .note-league {
    --nc: var(--league);
  }
  .note-change {
    --nc: var(--ash-dim);
  }
  .note-success {
    --nc: var(--good);
  }
  .note-profile {
    --nc: #b7c4d9;
    color: #d3dae5;
  }

  .logwarn {
    display: block;
    width: calc(100% - 1.2rem);
    margin: 0 0.6rem 0.4rem;
    padding: 0.3rem 0.5rem;
    border: 0;
    border-left: 2px solid var(--warn);
    background: rgb(223 147 83 / 0.1);
    color: #e3c9ae;
    font-size: 0.85rem;
    text-align: left;
    cursor: pointer;
  }

  .foot {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 0.5rem;
    padding: 0.32rem 0.75rem 0.42rem;
    border-top: 1px solid rgb(168 134 79 / 0.35);
    font-size: 0.85rem;
    color: var(--ash);
  }
  .foot b {
    margin-left: 0.3rem;
    font-family: var(--font-display);
    font-weight: 400;
    font-size: 0.98rem;
    color: var(--bone);
  }
  .foot i {
    margin-left: 0.45rem;
    font-style: normal;
  }
  .count {
    color: var(--ash-dim);
  }

  /* ---------- build ---------- */
  .build {
    --c: var(--cut-sm);
  }
  .build .panel {
    padding: 0.45rem 0.7rem 0.5rem 0.75rem;
  }
  .setup-title {
    font-family: var(--font-display);
    font-size: 0.98rem;
    color: var(--bronze-hi);
  }
  .groups {
    list-style: none;
    margin: 0.15rem 0 0;
    padding: 0;
  }
  .groups li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.05rem 0.55rem;
    padding: 0.1rem 0;
    line-height: 1.3;
  }
  .skill {
    color: var(--gem);
    font-weight: 600;
  }
  .sup {
    font-size: 0.9rem;
    color: var(--bone);
    opacity: 0.85;
  }
  .sup::before {
    content: '';
    display: inline-block;
    width: 0.3rem;
    height: 0.3rem;
    margin-right: 0.3rem;
    vertical-align: 0.12rem;
    transform: rotate(45deg);
    background: var(--gem);
    opacity: 0.65;
  }
  .gnote {
    flex-basis: 100%;
    font-size: 0.85rem;
    color: var(--ash);
  }
  .upcoming {
    margin-top: 0.2rem;
    font-size: 0.85rem;
    color: var(--ash);
  }
  .reminder {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.4rem;
    margin-top: 0.35rem;
    padding: 0.28rem 0.3rem 0.3rem 0.55rem;
    border-left: 2px solid var(--rc);
    background: color-mix(in srgb, var(--rc) 9%, transparent);
    clip-path: polygon(0 0, calc(100% - 0.4rem) 0, 100% 0.4rem, 100% 100%, 0 100%);
    font-size: 0.92rem;
    line-height: 1.3;
    --rc: var(--bronze-hi);
  }
  .kind-gear {
    --rc: var(--item);
  }
  .kind-vendor {
    --rc: var(--npc);
  }
  .kind-passive {
    --rc: var(--perm);
  }
  .reminder .kind {
    margin-right: 0.4rem;
    color: var(--rc);
    font-weight: 600;
  }
  .dismiss {
    position: relative;
    width: 1.1rem;
    height: 1.1rem;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--ash);
    cursor: pointer;
  }
  .dismiss:hover {
    color: var(--bone);
  }
  .dismiss::before,
  .dismiss::after {
    content: '';
    position: absolute;
    left: 50%;
    top: 50%;
    width: 0.6rem;
    height: 1.5px;
    background: currentColor;
    transform: translate(-50%, -50%) rotate(45deg);
  }
  .dismiss::after {
    transform: translate(-50%, -50%) rotate(-45deg);
  }
</style>
