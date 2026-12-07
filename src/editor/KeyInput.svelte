<script lang="ts">
  // Click, then press the key (or combination) to bind.
  let {
    value = $bindable(),
    allowModifiers = true,
    label,
  }: { value: string; allowModifiers?: boolean; label: string } = $props();

  let listening = $state(false);

  const CODE_NAMES: Record<string, string> = {
    ArrowLeft: 'Left',
    ArrowRight: 'Right',
    ArrowUp: 'Up',
    ArrowDown: 'Down',
    Space: 'Space',
    Enter: 'Enter',
    NumpadEnter: 'Enter',
    Escape: 'Escape',
    Tab: 'Tab',
    Backspace: 'Backspace',
    Insert: 'Insert',
    Delete: 'Delete',
    Home: 'Home',
    End: 'End',
    PageUp: 'PageUp',
    PageDown: 'PageDown',
    Backquote: 'Backquote',
    Minus: 'Minus',
    Equal: 'Equal',
    BracketLeft: 'BracketLeft',
    BracketRight: 'BracketRight',
    Backslash: 'Backslash',
    Semicolon: 'Semicolon',
    Quote: 'Quote',
    Comma: 'Comma',
    Period: 'Period',
    Slash: 'Slash',
    NumpadAdd: 'NumpadAdd',
    NumpadSubtract: 'NumpadSubtract',
    NumpadMultiply: 'NumpadMultiply',
    NumpadDivide: 'NumpadDivide',
    NumpadDecimal: 'NumpadDecimal',
  };

  function keyName(code: string): string | null {
    if (/^Key[A-Z]$/.test(code)) return code.slice(3);
    if (/^Digit\d$/.test(code)) return code.slice(5);
    if (/^F\d{1,2}$/.test(code)) return code;
    if (/^Numpad\d$/.test(code)) return code;
    return CODE_NAMES[code] ?? null;
  }

  function onkeydown(e: KeyboardEvent) {
    if (!listening) return;
    e.preventDefault();
    e.stopPropagation();
    const key = keyName(e.code);
    if (!key) return; // modifier on its own: wait for the main key
    const mods = allowModifiers
      ? [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift'].filter(Boolean)
      : [];
    value = [...mods, key].join('+');
    listening = false;
  }
</script>

<button
  class="key"
  class:listening
  aria-label="{label}: {value || 'not set'}. Click, then press a key."
  onclick={() => (listening = !listening)}
  onblur={() => (listening = false)}
  {onkeydown}
>
  {#if listening}
    Press a key…
  {:else if value}
    {#each value.split('+') as part, i (i)}{#if i > 0}<span class="plus">+</span>{/if}<kbd>{part}</kbd>{/each}
  {:else}
    <span class="unset">Not set</span>
  {/if}
</button>

<style>
  .key {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    min-width: 9rem;
    min-height: 2.1rem;
    padding: 0.3rem 0.6rem;
    border: 1px solid #2c3744;
    background: #0a0e13;
    color: var(--bone);
    cursor: pointer;
    clip-path: polygon(0.4rem 0, 100% 0, 100% calc(100% - 0.4rem), calc(100% - 0.4rem) 100%, 0 100%, 0 0.4rem);
  }
  .key.listening {
    border-color: var(--bronze-hi);
    color: var(--bronze-hi);
  }
  kbd {
    padding: 0.05rem 0.4rem;
    background: #1c2530;
    font: inherit;
    font-weight: 600;
    font-size: 0.9rem;
  }
  .plus {
    color: var(--ash);
  }
  .unset {
    color: var(--ash);
  }
</style>
