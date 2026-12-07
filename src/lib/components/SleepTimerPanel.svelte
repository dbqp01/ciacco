<script lang="ts">
    import { appStore } from '../stores/app.svelte';

    interface Props {
        variant?: 'compact' | 'sheet';
        onClose: () => void;
    }

    let { variant = 'compact', onClose }: Props = $props();

    const PRESETS = [15, 30, 45, 60] as const;

    function initialMode(): 'minutes' | 'track' {
        return appStore.sleepTimerMode === 'track' ? 'track' : 'minutes';
    }

    function initialMinutes(): number {
        if (appStore.sleepTimerMode !== 'off' && appStore.sleepTimerMode !== 'track') {
            const n = Number(appStore.sleepTimerMode);
            if (Number.isFinite(n) && n >= 5) return Math.min(120, Math.round(n));
        }
        return 25;
    }

    let pendingMode = $state<'minutes' | 'track'>(initialMode());
    let pendingMin = $state(initialMinutes());

    function activate() {
        if (pendingMode === 'track') {
            appStore.setSleepTimer('track');
        } else {
            appStore.setSleepTimer(`${pendingMin}`);
        }
        onClose();
    }

    function turnOff() {
        appStore.setSleepTimer('off');
        onClose();
    }
</script>

<div class="sleep-panel {variant}">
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

    {#if variant === 'sheet'}
        <div class="sp-ticks tabular-num">
            <span>5 min</span>
            <span>60 min</span>
            <span>120 min</span>
        </div>
    {/if}

    <div class="sp-presets">
        {#each PRESETS as m (m)}
            <button
                type="button"
                class="sp-chip tabular-num"
                class:selected={pendingMode === 'minutes' && pendingMin === m}
                onclick={() => {
                    pendingMode = 'minutes';
                    pendingMin = m;
                }}
            >
                {variant === 'sheet' ? `${m} min` : `${m}m`}
            </button>
        {/each}
        <button
            type="button"
            class="sp-chip"
            class:selected={pendingMode === 'track'}
            onclick={() => (pendingMode = 'track')}
        >
            {variant === 'sheet' ? 'Fin canción' : 'Fin'}
        </button>
    </div>

    <div class="sp-actions">
        {#if variant === 'sheet' || appStore.sleepTimerMode !== 'off'}
            <button type="button" class="sp-btn-ghost" onclick={turnOff}>Apagar</button>
        {/if}
        <button type="button" class="sp-btn-primary accent-transition" onclick={activate}>
            Activar
        </button>
    </div>
</div>

<style>
    .sleep-panel {
        display: flex;
        flex-direction: column;
        gap: 12px;
    }

    .sp-value {
        font-size: 20px;
        font-weight: 700;
        letter-spacing: -0.02em;
        color: var(--text-primary);
    }

    .sleep-panel.sheet .sp-value {
        text-align: center;
        font-size: 36px;
        padding: 12px 0 4px;
    }

    .sp-slider {
        width: 100%;
        accent-color: var(--accent-color);
        cursor: pointer;
    }

    .sleep-panel.sheet .sp-slider {
        height: 44px;
    }

    .sp-ticks {
        display: flex;
        justify-content: space-between;
        font-size: 12px;
        color: var(--text-muted);
        margin-top: -6px;
    }

    .sp-presets {
        display: grid;
        grid-template-columns: repeat(5, minmax(0, 1fr));
        gap: 5px;
    }

    .sleep-panel.sheet .sp-presets {
        display: flex;
        flex-wrap: wrap;
        justify-content: center;
        gap: 8px;
        padding: 6px 0 8px;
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

    .sleep-panel.sheet .sp-chip {
        min-height: 44px;
        min-width: 44px;
        padding: 0 16px;
        border-radius: 999px;
        border-color: var(--border-strong);
        font-size: 13px;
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

    .sleep-panel.sheet .sp-chip.selected {
        background: var(--accent-color);
        border-color: var(--accent-color);
        color: var(--color-on-accent);
    }

    .sp-actions {
        display: flex;
        gap: 8px;
        padding-top: 2px;
    }

    .sleep-panel.sheet .sp-actions {
        display: grid;
        grid-template-columns: 1fr 1fr;
        gap: 10px;
        padding-top: 4px;
    }

    .sp-btn-ghost,
    .sp-btn-primary {
        flex: 1;
        height: 34px;
        border-radius: 999px;
        font-size: 13px;
        font-weight: 600;
        transition:
            transform var(--dur-fast) var(--ease-spring),
            background-color var(--dur-fast) ease;
    }

    .sleep-panel.sheet .sp-btn-ghost,
    .sleep-panel.sheet .sp-btn-primary {
        height: 48px;
        font-size: 14px;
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
