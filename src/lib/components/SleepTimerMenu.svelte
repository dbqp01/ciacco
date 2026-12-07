<script lang="ts">
    import { DropdownMenu } from 'bits-ui';
    import { Timer } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';

    interface Props {
        side?: 'top' | 'bottom';
        variant?: 'bar' | 'topbar';
    }

    let { side = 'top', variant = 'bar' }: Props = $props();

    let open = $state(false);
    let pendingMode = $state<'minutes' | 'track'>('minutes');
    let pendingMin = $state(25);

    let sleepBadge = $derived(appStore.sleepTimerBadge);
    const presets = [15, 30, 45, 60];

    function syncPending() {
        if (appStore.sleepTimerMode === 'track') {
            pendingMode = 'track';
        } else if (appStore.sleepTimerMode !== 'off') {
            pendingMode = 'minutes';
            const n = Number(appStore.sleepTimerMode);
            if (Number.isFinite(n) && n >= 5) pendingMin = Math.min(120, Math.round(n));
        } else {
            pendingMode = 'minutes';
        }
    }

    function onOpenChange(next: boolean) {
        if (next) syncPending();
        open = next;
    }

    function activate() {
        if (pendingMode === 'track') {
            appStore.setSleepTimer('track');
        } else {
            appStore.setSleepTimer(`${pendingMin}`);
        }
        open = false;
    }

    function turnOff() {
        appStore.setSleepTimer('off');
        open = false;
    }
</script>

<DropdownMenu.Root {open} {onOpenChange}>
    <DropdownMenu.Trigger
        class="sleep-timer-trigger {variant} {sleepBadge ? 'active' : ''}"
        aria-label="Temporizador"
        title="Temporizador"
    >
        <Timer size={variant === 'topbar' ? 18 : 17} />
        {#if sleepBadge}
            <span class="timer-badge tabular-num">{sleepBadge}</span>
        {/if}
    </DropdownMenu.Trigger>
    <DropdownMenu.Portal>
        <DropdownMenu.Content class="dafhi-menu-content sleep-popover" {side} sideOffset={10} align="end">
            <div class="sp-head">
                <span class="sp-title">Temporizador</span>
                {#if sleepBadge}
                    <span class="sp-live tabular-num">{sleepBadge}</span>
                {/if}
            </div>

            <div class="sp-value tabular-num">
                {#if pendingMode === 'track'}
                    Al terminar la canción
                {:else}
                    {pendingMin} min
                {/if}
            </div>

            <input
                type="range"
                class="sp-slider"
                min="5"
                max="120"
                step="5"
                value={pendingMin}
                aria-label="Minutos del temporizador"
                oninput={(e) => {
                    pendingMode = 'minutes';
                    pendingMin = Number(e.currentTarget.value);
                }}
            />

            <div class="sp-presets">
                {#each presets as m (m)}
                    <button
                        type="button"
                        class="sp-chip tabular-num"
                        class:selected={pendingMode === 'minutes' && pendingMin === m}
                        onclick={() => {
                            pendingMode = 'minutes';
                            pendingMin = m;
                        }}
                    >
                        {m}m
                    </button>
                {/each}
                <button
                    type="button"
                    class="sp-chip"
                    class:selected={pendingMode === 'track'}
                    onclick={() => (pendingMode = 'track')}
                >
                    Fin
                </button>
            </div>

            <div class="sp-actions">
                {#if appStore.sleepTimerMode !== 'off'}
                    <button type="button" class="sp-btn-ghost" onclick={turnOff}>Apagar</button>
                {/if}
                <button type="button" class="sp-btn-primary accent-transition" onclick={activate}>
                    Activar
                </button>
            </div>
        </DropdownMenu.Content>
    </DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
    /* bits-ui renders the trigger & popover elements, so these classes are global. */
    :global(.sleep-timer-trigger) {
        height: 36px;
        min-width: 36px;
        padding: 0 8px;
        border-radius: var(--radius-sm);
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 5px;
        color: var(--text-secondary);
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart);
    }

    :global(.sleep-timer-trigger:hover) {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    :global(.sleep-timer-trigger.active) {
        color: var(--accent-text);
        background: var(--accent-soft);
    }

    :global(.sleep-timer-trigger.topbar) {
        height: 44px;
        min-height: 44px;
        padding: 0 12px;
        border-radius: 999px;
    }

    .timer-badge {
        font-size: 12px;
        font-weight: 600;
        line-height: 1;
    }

    :global(.sleep-popover) {
        width: 248px;
        padding: 14px;
        background: var(--bg-primary);
        border: 1px solid var(--border-strong);
        border-radius: var(--radius-lg);
        display: flex;
        flex-direction: column;
        gap: 12px;
    }

    .sp-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
    }

    .sp-title {
        font-size: 12px;
        font-weight: 600;
        color: var(--text-muted);
        text-transform: uppercase;
        letter-spacing: 0.06em;
    }

    .sp-live {
        font-size: 11.5px;
        font-weight: 600;
        color: var(--accent-text);
        background: var(--accent-soft);
        padding: 2px 7px;
        border-radius: 999px;
    }

    .sp-value {
        font-size: 20px;
        font-weight: 700;
        letter-spacing: -0.02em;
        color: var(--text-primary);
    }

    .sp-slider {
        width: 100%;
        accent-color: var(--accent-color);
        cursor: pointer;
    }

    .sp-presets {
        display: grid;
        grid-template-columns: repeat(5, minmax(0, 1fr));
        gap: 5px;
    }

    .sp-chip {
        height: 30px;
        border-radius: var(--radius-md);
        font-size: 12px;
        font-weight: 500;
        color: var(--text-secondary);
        border: 1px solid var(--border-subtle);
        background: transparent;
        transition:
            background-color var(--dur-fast) ease,
            color var(--dur-fast) ease,
            border-color var(--dur-fast) ease;
    }

    .sp-chip:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .sp-chip.selected {
        background: var(--accent-soft);
        color: var(--accent-text);
        border-color: var(--accent-ring);
        font-weight: 600;
    }

    .sp-actions {
        display: flex;
        gap: 8px;
        padding-top: 2px;
    }

    .sp-btn-ghost,
    .sp-btn-primary {
        flex: 1;
        height: 34px;
        border-radius: 999px;
        font-size: 13px;
        font-weight: 600;
        transition:
            transform var(--dur-fast) var(--spring),
            background-color var(--dur-fast) ease;
    }

    .sp-btn-ghost {
        border: 1px solid var(--border-strong);
        color: var(--text-primary);
    }

    .sp-btn-ghost:hover {
        background: var(--bg-hover);
    }

    .sp-btn-primary {
        background: var(--accent-color);
        color: var(--color-on-accent);
    }

    .sp-btn-primary:hover {
        background: var(--accent-color-hover);
    }

    .sp-btn-ghost:active,
    .sp-btn-primary:active {
        transform: scale(0.96);
    }
</style>
