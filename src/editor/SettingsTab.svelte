<script lang="ts">
  import { onMount } from 'svelte';
  import { api, areaMap, send } from '../lib/api.ts';
  import { DEFAULT_UI, type Ui } from '../lib/defaults.ts';
  import { DOMISTAE_RAW, importDomistae } from '../lib/importer/domistae.ts';
  import type { Guide, LogStatus, Settings } from '../lib/types.ts';
  import KeyInput from './KeyInput.svelte';

  let {
    settings = $bindable(),
    guide,
    customGuide,
    log,
  }: { settings: Settings; guide: Guide; customGuide: boolean; log: LogStatus | null } = $props();

  type BoolKey = 'autoAdvance' | 'showOptional' | 'showDone' | 'showCues' | 'showLeague' | 'showPatchNotes';
  const ui = $derived({ ...DEFAULT_UI, ...settings.ui } as Ui);

  let detected = $state<string[] | null>(null);
  let configDir = $state('');
  let guideStatus = $state('');
  let guideBusy = $state(false);
  let resetArmed = $state(false);

  onMount(async () => {
    configDir = await api.configDir();
  });

  async function detect() {
    detected = await api.detectLogPaths();
  }

  const HOTKEYS: { key: keyof Settings['hotkeys']; label: string }[] = [
    { key: 'nextZone', label: 'Next zone' },
    { key: 'prevZone', label: 'Previous zone' },
    { key: 'stepDone', label: 'Tick the current step' },
    { key: 'stepUndo', label: 'Untick the last step' },
    { key: 'toggleOverlay', label: 'Show or hide the overlay' },
    { key: 'toggleClickThrough', label: 'Toggle click-through' },
  ];

  async function updateGuide() {
    guideBusy = true;
    guideStatus = 'Downloading the guide from GitHub…';
    try {
      const g = await importDomistae({
        parse: (html) => new DOMParser().parseFromString(html, 'text/html'),
        fetchPage: async (f) => {
          const r = await fetch(DOMISTAE_RAW + f, { cache: 'no-store' });
          if (!r.ok) throw new Error(`${f} returned HTTP ${r.status}`);
          return r.text();
        },
        areaMap,
      });
      await api.saveGuide('domistae', JSON.stringify(g));
      const steps = g.acts.reduce((n, a) => n + a.sections.reduce((m, s) => m + s.items.filter((i) => i.kind === 'step').length, 0), 0);
      guideStatus = `Updated to patch ${g.patch ?? 'unknown'}: ${g.acts.length} acts, ${steps} steps.`;
    } catch (e) {
      guideStatus = `Update failed: ${e instanceof Error ? e.message : String(e)}. The current guide is unchanged.`;
    } finally {
      guideBusy = false;
    }
  }

  async function useBundled() {
    await api.deleteGuide('domistae');
    guideStatus = 'Switched back to the copy that ships with the app.';
  }

  function resetRun() {
    if (!resetArmed) {
      resetArmed = true;
      setTimeout(() => (resetArmed = false), 3000);
      return;
    }
    resetArmed = false;
    void send('progress:reset', null);
  }

  const fmtDate = (iso: string) => new Date(iso).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
</script>

{#snippet toggle(key: BoolKey, label: string, hint?: string)}
  <label class="toggle">
    <input type="checkbox" checked={ui[key]} onchange={(e) => (settings.ui[key] = e.currentTarget.checked)} />
    <span>{label}{#if hint}<small>{hint}</small>{/if}</span>
  </label>
{/snippet}

<div class="settings">
  <section class="card">
    <h2 class="section-title">Game log</h2>
    <p class="hint">
      The overlay follows your zones and level-ups by reading PoE2's Client.txt. Leave this empty to find it
      automatically.
    </p>
    <div class="row">
      <input class="grow" bind:value={settings.clientLog} placeholder="Found automatically" aria-label="Client.txt location" />
      <button class="btn" onclick={detect}>Find it</button>
    </div>
    {#if detected}
      {#if detected.length}
        <ul class="paths">
          {#each detected as p (p)}
            <li><button class="link" onclick={() => (settings.clientLog = p)}>{p}</button></li>
          {/each}
        </ul>
      {:else}
        <p class="hint warn">No Client.txt found in the usual Steam or standalone folders. Paste the path to the logs folder's Client.txt.</p>
      {/if}
    {/if}
    {#if log}
      <p class="status" class:bad={!!log.error || !log.path}>
        {#if log.error}{log.error}{#if log.path} ({log.path}){/if}{:else if log.path}Reading {log.path}{:else}Client.txt not found{/if}
      </p>
    {/if}
  </section>

  <section class="card">
    <h2 class="section-title">Overlay</h2>
    <div class="sliders">
      <label class="field">
        <span>Size {Math.round(ui.scale * 100)}%</span>
        <input type="range" min="0.8" max="1.6" step="0.05" bind:value={settings.ui.scale} />
      </label>
      <label class="field">
        <span>Background {Math.round(ui.opacity * 100)}%</span>
        <input type="range" min="0.1" max="1" step="0.02" bind:value={settings.ui.opacity} />
      </label>
      <label class="field">
        <span>Tallest step list {ui.maxHeight}px</span>
        <input type="range" min="240" max="1000" step="20" bind:value={settings.ui.maxHeight} />
      </label>
    </div>
    <div class="toggles">
      {@render toggle('autoAdvance', 'Move to the zone you enter', 'Uses Client.txt')}
      {@render toggle('showOptional', 'Show optional steps')}
      {@render toggle('showDone', 'Show steps you have ticked')}
      {@render toggle('showCues', 'Show visual cues')}
      {@render toggle('showLeague', 'Show league steps')}
      {@render toggle('showPatchNotes', 'Show patch-change notes')}
    </div>
    <div class="row">
      <button class="btn" onclick={() => api.resetOverlayPosition()}>Move overlay back under the minimap</button>
      <button class="btn danger" onclick={resetRun}>{resetArmed ? 'Click again to clear all ticks' : 'Start a new run'}</button>
    </div>
  </section>

  <section class="card">
    <h2 class="section-title">Hiding</h2>
    <div class="toggles">
      <label class="toggle">
        <input type="checkbox" bind:checked={settings.hideOnInventory} />
        <span>Hide while the inventory is open</span>
      </label>
      <label class="toggle">
        <input type="checkbox" bind:checked={settings.onlyWhenGameFocused} />
        <span>Only show while PoE2 is in front</span>
      </label>
      <label class="toggle">
        <input type="checkbox" bind:checked={settings.zoneChangeClosesPanels} />
        <span>Changing zone closes the inventory<small>Brings the overlay back after a loading screen</small></span>
      </label>
      <label class="toggle">
        <input type="checkbox" bind:checked={settings.clickThrough} />
        <span>Click-through<small>Clicks go to the game; use hotkeys</small></span>
      </label>
    </div>
    <div class="keys">
      <span>Inventory key in game</span>
      <KeyInput bind:value={settings.inventoryKey} allowModifiers={false} label="Inventory key" />
      <span>Chat key in game</span>
      <KeyInput bind:value={settings.chatKey} allowModifiers={false} label="Chat key" />
      <span>Keys that close all panels</span>
      <div class="row wrap">
        {#each settings.closePanelKeys as _, i (i)}
          <KeyInput bind:value={settings.closePanelKeys[i]} allowModifiers={false} label="Close panels key" />
          <button class="link" onclick={() => settings.closePanelKeys.splice(i, 1)}>Remove</button>
        {/each}
        <button class="link" onclick={() => settings.closePanelKeys.push('')}>Add key</button>
      </div>
    </div>
    <p class="hint">
      Opening the inventory by clicking (stash, vendors) isn't seen. Press a close-panels key to bring the overlay back.
    </p>
  </section>

  <section class="card">
    <h2 class="section-title">Hotkeys</h2>
    <p class="hint">These work while PoE2 is in front and don't block the key from reaching the game.</p>
    <div class="keys">
      {#each HOTKEYS as h (h.key)}
        <span>{h.label}</span>
        <KeyInput bind:value={settings.hotkeys[h.key]} label={h.label} />
      {/each}
    </div>
  </section>

  <section class="card">
    <h2 class="section-title">Guide</h2>
    <p class="hint">
      {guide.name}, patch {guide.patch ?? 'unknown'}, {customGuide ? 'downloaded' : 'shipped with the app'}
      {fmtDate(guide.importedAt)}. MIT License, by domistae: {guide.source}
    </p>
    <div class="row">
      <button class="btn primary" onclick={updateGuide} disabled={guideBusy}>Download the latest guide</button>
      {#if customGuide}<button class="btn" onclick={useBundled} disabled={guideBusy}>Use the shipped copy</button>{/if}
    </div>
    {#if guideStatus}<p class="status">{guideStatus}</p>{/if}
  </section>

  <section class="card">
    <h2 class="section-title">Data</h2>
    <p class="hint">Profiles, progress and settings are saved in <span class="path">{configDir}</span></p>
  </section>
</div>

<style>
  .settings {
    display: grid;
    gap: 0.9rem;
    align-content: start;
  }
  .card {
    display: grid;
    gap: 0.7rem;
  }
  .card .section-title {
    margin: 0;
  }
  .hint {
    margin: 0;
  }
  .hint.warn {
    color: var(--warn);
  }
  .paths {
    margin: 0;
    padding-left: 1.2rem;
  }
  .status {
    margin: 0;
    font-size: 0.9rem;
    color: var(--good);
    user-select: text;
  }
  .status.bad {
    color: var(--warn);
  }
  .sliders {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 1.2rem;
  }
  .toggles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.55rem 1.5rem;
  }
  .toggle {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    cursor: pointer;
  }
  .toggle input {
    position: relative;
    top: 0.15rem;
  }
  .toggle small {
    display: block;
    color: var(--ash);
    font-size: 0.85rem;
  }
  .keys {
    display: grid;
    grid-template-columns: 14rem auto;
    align-items: center;
    justify-content: start;
    gap: 0.5rem 1rem;
  }
  .keys > span {
    color: var(--ash);
  }
  .keys :global(.key) {
    justify-self: start;
  }
  .wrap {
    flex-wrap: wrap;
  }
  .path {
    color: var(--bone);
    user-select: text;
  }
</style>
