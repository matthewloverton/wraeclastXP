<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { api, BUNDLED_GUIDE, loadGuide, on, send } from '../lib/api.ts';
  import { CLASS_SUGGESTIONS, DEFAULT_PROFILE, DEFAULT_UI, newId, newProfile, slug } from '../lib/defaults.ts';
  import { buildRoute } from '../lib/route.ts';
  import type { Guide, LogStatus, Profile, Settings } from '../lib/types.ts';
  import BuildTab from './BuildTab.svelte';
  import RemindersTab from './RemindersTab.svelte';
  import RouteTab from './RouteTab.svelte';
  import SettingsTab from './SettingsTab.svelte';

  type Tab = 'build' | 'reminders' | 'route' | 'settings';
  const TABS: { id: Exclude<Tab, 'settings'>; label: string }[] = [
    { id: 'build', label: 'Build' },
    { id: 'reminders', label: 'Reminders' },
    { id: 'route', label: 'Route' },
  ];
  const win = getCurrentWindow();

  function asTab(s: string): Tab | null {
    return (['build', 'reminders', 'route', 'settings'] as const).includes(s as Tab) ? (s as Tab) : null;
  }

  let guide = $state<Guide>(BUNDLED_GUIDE);
  let customGuide = $state(false);
  let profiles = $state<Profile[]>([]);
  let settings = $state<Settings | null>(null);
  let log = $state<LogStatus | null>(null);
  let currentSection = $state('');
  let selectedId = $state('default');
  let tab = $state<Tab>(asTab(location.hash.slice(1)) ?? 'build');
  let creating = $state(false);
  let newName = $state('');
  let newClass = $state('');
  let importing = $state(false);
  let importText = $state('');
  let importError = $state('');
  let copied = $state(false);
  let deleteArmed = $state(false);
  let saveState = $state<'' | 'saving' | 'saved' | 'error'>('');

  const selIdx = $derived(profiles.findIndex((p) => p.id === selectedId));
  const selected = $derived(selIdx >= 0 ? profiles[selIdx] : DEFAULT_PROFILE);
  const editable = $derived(selIdx >= 0);
  const route = $derived(buildRoute(guide, selected, true));
  const activeId = $derived((settings?.ui as { activeProfile?: string } | undefined)?.activeProfile ?? 'default');

  /** Fill anything missing so older or hand-written profiles load cleanly. */
  function normalize(p: Partial<Profile>): Profile {
    const d = structuredClone(DEFAULT_PROFILE);
    const obj = (v: unknown) => (v && typeof v === 'object' && !Array.isArray(v) ? v : {});
    const arr = (v: unknown) => (Array.isArray(v) ? v : []);
    return {
      ...d,
      ...p,
      id: p.id ?? newId('profile'),
      name: p.name ?? 'Unnamed profile',
      gemSetups: arr(p.gemSetups),
      reminders: arr(p.reminders),
      hiddenSteps: arr(p.hiddenSteps),
      sectionNotes: obj(p.sectionNotes) as Profile['sectionNotes'],
      editedSteps: obj(p.editedSteps) as Profile['editedSteps'],
      addedSteps: obj(p.addedSteps) as Profile['addedSteps'],
    };
  }

  // ---------- autosave ----------
  const savedJson = new Map<string, string>();
  const timers = new Map<string, number>();
  $effect(() => {
    for (const p of profiles) {
      const json = JSON.stringify(p);
      if (savedJson.get(p.id) === json) continue;
      clearTimeout(timers.get(p.id));
      saveState = 'saving';
      timers.set(
        p.id,
        window.setTimeout(async () => {
          try {
            await api.saveProfile({ ...JSON.parse(json), updatedAt: new Date().toISOString() });
            savedJson.set(p.id, json);
            saveState = 'saved';
          } catch {
            saveState = 'error';
          }
        }, 400),
      );
    }
  });

  let settingsJson = '';
  let settingsTimer: number | undefined;
  const settingsKey = (s: Settings) => JSON.stringify({ ...s, overlayPos: null });
  $effect(() => {
    if (!settings) return;
    const json = settingsKey(settings);
    if (json === settingsJson) return;
    clearTimeout(settingsTimer);
    settingsTimer = window.setTimeout(async () => {
      settingsJson = json;
      await api.saveSettings(JSON.parse(json));
    }, 300);
  });

  function adoptSettings(s: Settings) {
    s.ui = { ...DEFAULT_UI, ...s.ui };
    const json = settingsKey(s);
    if (json === settingsJson) return; // our own save echoing back
    settingsJson = json;
    settings = s;
  }

  // ---------- profile actions ----------
  function select(id: string) {
    selectedId = id;
    deleteArmed = false;
    if (tab === 'settings') tab = 'build';
  }

  function setActive(id: string) {
    if (settings) settings.ui = { ...settings.ui, activeProfile: id } as Settings['ui'];
  }

  function createProfile(e: SubmitEvent) {
    e.preventDefault();
    const cls = newClass.trim();
    const p = newProfile(newName.trim() || `${cls || 'My'} leveling`, cls || undefined);
    profiles.push(p);
    selectedId = p.id;
    setActive(p.id);
    creating = false;
    newName = '';
    newClass = '';
    tab = 'build';
  }

  function duplicate() {
    const copy = normalize({
      ...structuredClone($state.snapshot(selected)),
      id: `${slug(selected.name)}-${newId()}`,
      name: `${selected.name} (copy)`,
    });
    profiles.push(copy);
    selectedId = copy.id;
  }

  async function remove() {
    if (!deleteArmed) {
      deleteArmed = true;
      setTimeout(() => (deleteArmed = false), 3000);
      return;
    }
    const id = selected.id;
    clearTimeout(timers.get(id));
    await api.deleteProfile(id);
    savedJson.delete(id);
    profiles.splice(selIdx, 1);
    if (activeId === id) setActive('default');
    selectedId = 'default';
    deleteArmed = false;
  }

  async function exportProfile() {
    await navigator.clipboard.writeText(JSON.stringify($state.snapshot(selected), null, 2));
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }

  function importProfile() {
    try {
      const raw = JSON.parse(importText) as Partial<Profile>;
      if (!raw || typeof raw.name !== 'string') throw new Error('no name');
      const p = normalize({ ...raw, id: `${slug(raw.name)}-${newId()}` });
      profiles.push(p);
      selectedId = p.id;
      importing = false;
      importText = '';
      importError = '';
      tab = 'build';
    } catch {
      importError = "That text isn't a profile. Paste exactly what Export copied.";
    }
  }

  function gotoSection(id: string) {
    currentSection = id;
    void send('progress:goto', id);
  }

  $effect(() => {
    if (tab === 'route') void api.getProgress().then((p) => (currentSection = p?.section ?? currentSection));
  });

  onMount(() => {
    const subs = [
      on('settings:changed', adoptSettings),
      on('game:log', (s) => (log = s)),
      on('guide:changed', async () => {
        const g = await loadGuide();
        guide = g.guide;
        customGuide = g.custom;
      }),
      on('editor:tab', (t) => {
        const v = asTab(t);
        if (v) tab = v;
      }),
    ];
    void (async () => {
      const [g, ps, s, gs, pr] = await Promise.all([
        loadGuide(),
        api.listProfiles(),
        api.getSettings(),
        api.getGameState(),
        api.getProgress(),
      ]);
      guide = g.guide;
      customGuide = g.custom;
      const list = ps.map(normalize).sort((a, b) => a.name.localeCompare(b.name));
      for (const p of list) savedJson.set(p.id, JSON.stringify(p));
      profiles = list;
      adoptSettings(s);
      log = gs.log;
      currentSection = pr?.section ?? '';
      if (list.some((p) => p.id === activeId)) selectedId = activeId;
    })();
    return () => subs.forEach((u) => void u.then((f) => f()));
  });
</script>

<div class="app">
  <header class="titlebar" data-tauri-drag-region>
    <span class="logo" data-tauri-drag-region></span>
    <span class="appname" data-tauri-drag-region>wraeclastXP</span>
    <span class="save {saveState}" data-tauri-drag-region>
      {saveState === 'saving' ? 'Saving…' : saveState === 'saved' ? 'Saved' : saveState === 'error' ? "Couldn't save" : ''}
    </span>
    <div class="win">
      <button class="min" onclick={() => win.minimize()} aria-label="Minimise"></button>
      <button class="close" onclick={() => win.close()} aria-label="Close"></button>
    </div>
  </header>

  <aside class="rail">
    <h2>Profiles</h2>
    <ul class="profiles">
      <li>
        <button class="pitem" class:sel={selectedId === 'default' && tab !== 'settings'} onclick={() => select('default')}>
          <span class="dia" class:active={activeId === 'default'}></span>
          <span class="pname">Domistae's route</span>
          <span class="pcls">Default, any class</span>
        </button>
      </li>
      {#each profiles as p (p.id)}
        <li>
          <button class="pitem" class:sel={selectedId === p.id && tab !== 'settings'} onclick={() => select(p.id)}>
            <span class="dia" class:active={activeId === p.id}></span>
            <span class="pname">{p.name}</span>
            <span class="pcls">{[p.className, p.ascendancy].filter(Boolean).join(', ') || 'No class set'}</span>
          </button>
        </li>
      {/each}
    </ul>

    {#if creating}
      <form class="newform" onsubmit={createProfile}>
        <label class="field"><span>Name</span><input bind:value={newName} placeholder="Ice Strike Invoker" /></label>
        <label class="field">
          <span>Class</span>
          <input bind:value={newClass} list="rail-classes" placeholder="Monk" />
          <datalist id="rail-classes">{#each CLASS_SUGGESTIONS as c (c)}<option value={c}></option>{/each}</datalist>
        </label>
        <p class="hint">Starts as Domistae's route. You add gem setups, reminders and steps on top.</p>
        <div class="row">
          <button class="btn primary small" type="submit">Create profile</button>
          <button class="btn ghost small" type="button" onclick={() => (creating = false)}>Cancel</button>
        </div>
      </form>
    {:else}
      <div class="railactions">
        <button class="btn" onclick={() => (creating = true)}>New profile</button>
        <button class="link" onclick={() => (importing = true)}>Import a profile</button>
      </div>
    {/if}

    <span class="grow"></span>
    <button class="pitem settings" class:sel={tab === 'settings'} onclick={() => (tab = 'settings')}>
      <span class="gear"></span><span class="pname">Settings</span>
    </button>
  </aside>

  <main>
    {#if tab === 'settings'}
      {#if settings}
        <SettingsTab bind:settings {guide} {customGuide} {log} />
      {/if}
    {:else}
      <div class="phead">
        <div class="ptitle">
          <h1>{selected.name}</h1>
          <p class="sub">
            {#if selected.id === 'default'}
              Class-agnostic route by domistae
            {:else}
              {[selected.className, selected.ascendancy].filter(Boolean).join(', ') || 'Set a class on the Build tab'}
            {/if}
          </p>
        </div>
        <div class="row">
          {#if activeId === selected.id}
            <span class="inuse"><span class="dia active"></span>Shown in the overlay</span>
          {:else}
            <button class="btn primary" onclick={() => setActive(selected.id)}>Show in overlay</button>
          {/if}
          {#if editable}
            <button class="btn" onclick={duplicate}>Duplicate</button>
            <button class="btn" onclick={exportProfile}>{copied ? 'Copied' : 'Export'}</button>
            <button class="btn danger" onclick={remove}>{deleteArmed ? 'Click again to delete' : 'Delete'}</button>
          {:else}
            <button class="btn" onclick={() => (creating = true)}>Create a profile from this</button>
          {/if}
        </div>
      </div>

      <nav class="tabs" aria-label="Profile sections">
        {#each TABS as t (t.id)}
          <button class:on={tab === t.id} onclick={() => (tab = t.id)}>{t.label}</button>
        {/each}
      </nav>

      <div class="content">
        {#if tab === 'route'}
          {#if editable}
            <RouteTab bind:profile={profiles[selIdx]} {route} editable current={currentSection} onGoto={gotoSection} />
          {:else}
            <RouteTab profile={DEFAULT_PROFILE} {route} editable={false} current={currentSection} onGoto={gotoSection} />
          {/if}
        {:else if !editable}
          <div class="callout">
            {selected.description}
            <div class="row cta"><button class="btn primary" onclick={() => (creating = true)}>Create a profile</button></div>
          </div>
        {:else if tab === 'build'}
          <BuildTab bind:profile={profiles[selIdx]} {route} />
        {:else if tab === 'reminders'}
          <RemindersTab bind:profile={profiles[selIdx]} {route} />
        {/if}
      </div>
    {/if}
  </main>

  {#if importing}
    <div class="modal" role="dialog" aria-modal="true" aria-label="Import a profile">
      <div class="card dialog">
        <h2 class="section-title">Import a profile</h2>
        <p class="hint">Paste a profile someone exported. It's added as a new profile; nothing is replaced.</p>
        <textarea bind:value={importText} rows="10" aria-label="Profile text"></textarea>
        {#if importError}<p class="err">{importError}</p>{/if}
        <div class="row">
          <button class="btn primary" onclick={importProfile} disabled={!importText.trim()}>Import</button>
          <button class="btn ghost" onclick={() => ((importing = false), (importError = ''))}>Cancel</button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .app {
    display: grid;
    grid-template-columns: 16rem 1fr;
    grid-template-rows: 2.5rem 1fr;
    height: 100vh;
    border: 1px solid #3b3223;
  }

  /* ---------- title bar ---------- */
  .titlebar {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding-left: 0.9rem;
    background: #0b0f14;
    border-bottom: 1px solid #262019;
  }
  .logo {
    width: 0.7rem;
    height: 0.7rem;
    transform: rotate(45deg);
    border: 1px solid var(--bronze);
    background: var(--bronze-hi);
    box-shadow: inset 0 0 0 2px #0b0f14;
  }
  .appname {
    font-family: var(--font-display);
    font-size: 1.05rem;
    color: var(--bronze-hi);
    letter-spacing: 0.02em;
  }
  .save {
    font-size: 0.85rem;
    color: var(--ash-dim);
  }
  .save.error {
    color: var(--warn);
  }
  .win {
    display: flex;
    margin-left: auto;
    height: 100%;
  }
  .win button {
    position: relative;
    width: 2.9rem;
    height: 100%;
    border: 0;
    background: transparent;
    color: var(--ash);
    cursor: pointer;
  }
  .win button:hover {
    background: #1a2028;
    color: var(--bone);
  }
  .win .close:hover {
    background: #6b2b22;
  }
  .min::before {
    content: '';
    position: absolute;
    left: 50%;
    top: 50%;
    width: 0.7rem;
    height: 1px;
    background: currentColor;
    transform: translateX(-50%);
  }
  .close::before,
  .close::after {
    content: '';
    position: absolute;
    left: 50%;
    top: 50%;
    width: 0.8rem;
    height: 1px;
    background: currentColor;
    transform: translate(-50%, -50%) rotate(45deg);
  }
  .close::after {
    transform: translate(-50%, -50%) rotate(-45deg);
  }

  /* ---------- rail ---------- */
  .rail {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    min-height: 0;
    padding: 1rem 0.7rem 0.8rem;
    background: #0b1015;
    border-right: 1px solid #1f2731;
    overflow-y: auto;
  }
  .rail h2 {
    margin: 0 0 0 0.5rem;
    font-family: var(--font-display);
    font-weight: 400;
    font-size: 1.05rem;
    color: var(--ash);
  }
  .profiles {
    display: grid;
    gap: 0.15rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .pitem {
    display: grid;
    grid-template-columns: 1.3rem 1fr;
    grid-template-rows: auto auto;
    align-items: center;
    width: 100%;
    padding: 0.45rem 0.5rem;
    border: 0;
    background: transparent;
    text-align: left;
    cursor: pointer;
    clip-path: polygon(0 0, calc(100% - 0.5rem) 0, 100% 0.5rem, 100% 100%, 0 100%);
  }
  .pitem:hover {
    background: #131a22;
  }
  .pitem.sel {
    background: #18212b;
    box-shadow: inset 2px 0 0 var(--bronze-hi);
  }
  .pname {
    grid-column: 2;
    color: var(--bone);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pcls {
    grid-column: 2;
    font-size: 0.85rem;
    color: var(--ash);
  }
  .dia {
    grid-row: 1 / span 2;
    width: 0.55rem;
    height: 0.55rem;
    transform: rotate(45deg);
    border: 1px solid var(--bronze-dim);
  }
  .dia.active {
    border-color: var(--bronze-hi);
    background: var(--bronze-hi);
    box-shadow: 0 0 8px rgb(220 183 122 / 0.5);
  }
  .gear {
    width: 0.6rem;
    height: 0.6rem;
    border: 1px solid var(--ash);
    transform: rotate(45deg);
  }
  .settings {
    grid-template-rows: auto;
  }
  .railactions {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    padding: 0.3rem 0.3rem 0;
  }
  .newform {
    display: grid;
    gap: 0.55rem;
    padding: 0.7rem;
    background: #121820;
  }
  .newform .hint {
    margin: 0;
  }
  .grow {
    flex: 1;
  }

  /* ---------- main ---------- */
  main {
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    padding: 1.2rem 1.6rem 2rem;
  }
  .phead {
    display: flex;
    justify-content: space-between;
    align-items: end;
    gap: 1rem;
    flex-wrap: wrap;
  }
  h1 {
    margin: 0;
    font-family: var(--font-display);
    font-weight: 400;
    font-size: 1.9rem;
    line-height: 1.1;
    color: #f0e7d3;
  }
  .sub {
    margin: 0.2rem 0 0;
    color: var(--ash);
  }
  .inuse {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    margin-right: 0.4rem;
    color: var(--bronze-hi);
  }
  .tabs {
    display: flex;
    gap: 1.4rem;
    margin: 1.1rem 0 1.2rem;
    border-bottom: 1px solid #222b36;
  }
  .tabs button {
    position: relative;
    padding: 0.5rem 0.1rem;
    border: 0;
    background: none;
    color: var(--ash);
    font-family: var(--font-display);
    font-size: 1.05rem;
    cursor: pointer;
  }
  .tabs button:hover {
    color: var(--bone);
  }
  .tabs button.on {
    color: var(--bronze-hi);
  }
  .tabs button.on::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: -1px;
    height: 2px;
    background: var(--bronze-hi);
    clip-path: polygon(0 0, 100% 0, calc(100% - 2px) 100%, 2px 100%);
  }
  .content {
    flex: 1;
  }
  .cta {
    margin-top: 0.8rem;
  }

  .modal {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgb(5 8 11 / 0.7);
  }
  .dialog {
    display: grid;
    gap: 0.7rem;
    width: min(36rem, 90vw);
  }
  .dialog .hint,
  .dialog .section-title {
    margin: 0;
  }
  .err {
    margin: 0;
    color: var(--warn);
  }
</style>
