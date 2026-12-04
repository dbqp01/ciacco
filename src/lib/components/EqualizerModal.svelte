<script lang="ts">
    import { Select, Slider, Switch } from 'bits-ui';
    import { Check, ChevronDown, RotateCcw, X } from 'lucide-svelte';
    import { tick } from 'svelte';
    import { setEqualizerCmd } from '../api';
    import { appStore } from '../stores/app.svelte';

    const BAND_LABELS = ['32Hz', '64Hz', '125Hz', '250Hz', '500Hz', '1kHz', '2kHz', '4kHz', '8kHz', '16kHz'];

    const EQ_PRESETS: Record<string, number[]> = {
        Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        'Bass Boost': [6, 5, 4, 2, 0.5, 0, 0, 0.5, 1, 1.5],
        Rock: [4.5, 3.5, 2, 0.5, -1, -0.5, 1.5, 3, 4, 4.5],
        Pop: [-1, 1.5, 3.5, 4, 2.5, 0, -1, -1, 1, 2],
        Electronic: [5, 4, 1.5, 0, -1.5, 1, 2.5, 3.5, 4.5, 5],
        Acoustic: [2.5, 2, 1, 1, 2, 1.5, 2.5, 3, 2.5, 1.5],
        Vocal: [-2, -1.5, 0, 2.5, 4.5, 4.5, 3, 1.5, 0, -1],
        Jazz: [3, 2, 1, 2, -1, -1, 0, 1.5, 2.5, 3],
    };

    // Display names only; preset keys stay English because they are persisted.
    const PRESET_LABELS: Record<string, string> = {
        Flat: 'Plano',
        'Bass Boost': 'Más graves',
        Rock: 'Rock',
        Pop: 'Pop',
        Electronic: 'Electrónica',
        Acoustic: 'Acústica',
        Vocal: 'Voces',
        Jazz: 'Jazz',
        Custom: 'Personalizado',
    };

    const presetItems = Object.keys(EQ_PRESETS).map((name) => ({ value: name, label: PRESET_LABELS[name] }));

    let eq = $derived(appStore.equalizer);

    let panelEl = $state<HTMLDivElement | null>(null);
    // Dragging only touches this local mirror; the store/backend is written on commit.
    let bands = $state<number[]>(appStore.equalizer.bands.slice());

    $effect(() => {
        bands = eq.bands.slice();
    });

    // Move focus into the dialog on open and restore it on close.
    $effect(() => {
        if (!appStore.eqModalOpen) return;
        const previous = document.activeElement as HTMLElement | null;
        void tick().then(() => panelEl?.focus());
        return () => previous?.focus?.();
    });

    function handlePanelKeydown(e: KeyboardEvent) {
        if (e.key === 'Escape') {
            appStore.eqModalOpen = false;
            return;
        }
        if (e.key !== 'Tab' || !panelEl) return;
        const focusables = Array.from(
            panelEl.querySelectorAll<HTMLElement>(
                'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
            ),
        );
        if (focusables.length === 0) {
            e.preventDefault();
            return;
        }
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        const active = document.activeElement;
        if (e.shiftKey && (active === first || active === panelEl)) {
            e.preventDefault();
            last.focus();
        } else if (!e.shiftKey && (active === last || active === panelEl)) {
            e.preventDefault();
            first.focus();
        }
    }

    function toggleEnabled(checked: boolean) {
        void appStore.setEqualizer({
            ...eq,
            enabled: checked,
        });
    }

    function applyPreset(name: string) {
        const presetBands = EQ_PRESETS[name] ?? EQ_PRESETS.Flat;
        void appStore.setEqualizer({
            enabled: true,
            preset: name,
            bands: [...presetBands],
        });
    }

    function updateBand(index: number, value: number) {
        const next = [...bands];
        while (next.length < 10) next.push(0);
        next[index] = value;
        bands = next;
        // Live audio preview only; the disk write happens in commitBands.
        void setEqualizerCmd({ enabled: true, preset: 'Custom', bands: next });
    }

    function commitBands() {
        void appStore.setEqualizer({
            ...eq,
            enabled: true,
            preset: 'Custom',
            bands: [...bands],
        });
    }

    function resetEq() {
        void appStore.setEqualizer({
            ...eq,
            preset: 'Flat',
            bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        });
    }

    function formatDb(v: number): string {
        if (v > 0) return `+${v.toFixed(v % 1 === 0 ? 0 : 1)}`;
        if (v < 0) return v.toFixed(v % 1 === 0 ? 0 : 1);
        return '0';
    }
</script>

{#if appStore.eqModalOpen}
    <div
        class="eq-backdrop"
        role="presentation"
        onclick={() => {
            appStore.eqModalOpen = false;
        }}
    >
        <div
            class="eq-panel"
            role="dialog"
            aria-modal="true"
            aria-label="Ecualizador"
            tabindex="-1"
            bind:this={panelEl}
            onclick={(e) => e.stopPropagation()}
            onkeydown={handlePanelKeydown}
        >
            <header class="eq-header">
                <h2>Ecualizador</h2>

                <div class="eq-header-controls">
                    <label class="enable-toggle">
                        <span>{eq.enabled ? 'Activado' : 'Desactivado'}</span>
                        <Switch.Root
                            class="dp-switch"
                            checked={eq.enabled}
                            aria-label="Activar ecualizador"
                            onCheckedChange={toggleEnabled}
                        >
                            <Switch.Thumb class="dp-switch-thumb" />
                        </Switch.Root>
                    </label>

                    <button
                        class="close-btn"
                        aria-label="Cerrar ecualizador"
                        onclick={() => {
                            appStore.eqModalOpen = false;
                        }}
                    >
                        <X size={16} />
                    </button>
                </div>
            </header>

            <div class="eq-toolbar">
                <div class="preset-group">
                    <span class="toolbar-label">Ajuste</span>
                    <Select.Root
                        type="single"
                        value={eq.preset}
                        items={presetItems}
                        onValueChange={(v) => applyPreset(v)}
                    >
                        <Select.Trigger class="dopamine-select-trigger" aria-label="Ajuste del ecualizador">
                            <span>{PRESET_LABELS[eq.preset] ?? eq.preset}</span>
                            <ChevronDown size={13} />
                        </Select.Trigger>
                        <Select.Portal>
                            <Select.Content class="dopamine-menu-content" sideOffset={4} align="start">
                                {#each presetItems as item (item.value)}
                                    <Select.Item
                                        value={item.value}
                                        label={item.label}
                                        class="dopamine-menu-item"
                                    >
                                        {#snippet children({ selected })}
                                            <span>{item.label}</span>
                                            {#if selected}
                                                <Check size={13} />
                                            {/if}
                                        {/snippet}
                                    </Select.Item>
                                {/each}
                            </Select.Content>
                        </Select.Portal>
                    </Select.Root>
                </div>

                <button class="reset-btn" onclick={resetEq} title="Poner todas las bandas en 0 dB">
                    <RotateCcw size={13} />
                    <span>Restablecer</span>
                </button>
            </div>

            <div class="bands-stage" class:disabled={!eq.enabled}>
                <div class="db-guides" aria-hidden="true">
                    <span class="tabular-num">+12 dB</span>
                    <span class="tabular-num">0 dB</span>
                    <span class="tabular-num">-12 dB</span>
                </div>

                <div class="bands-grid">
                    {#each BAND_LABELS as label, idx (label)}
                        {@const val = bands[idx] ?? eq.bands[idx] ?? 0}
                        <div class="band-col">
                            <span class="band-db tabular-num" class:boosted={val > 0} class:cut={val < 0}>
                                {formatDb(val)}
                            </span>
                            <div class="band-slider-wrap">
                                <Slider.Root
                                    type="single"
                                    orientation="vertical"
                                    class="eq-slider-root"
                                    min={-12}
                                    max={12}
                                    step={0.5}
                                    value={val}
                                    onValueChange={(v) => updateBand(idx, v)}
                                    onValueCommit={commitBands}
                                >
                                    {#snippet children()}
                                        <span class="eq-track">
                                            <span class="eq-zero-tick"></span>
                                            <Slider.Range class="eq-range" />
                                        </span>
                                        <Slider.Thumb
                                            index={0}
                                            class="eq-thumb"
                                            aria-label={`Ganancia ${label}`}
                                        />
                                    {/snippet}
                                </Slider.Root>
                            </div>
                            <span class="band-freq tabular-num">{label}</span>
                        </div>
                    {/each}
                </div>
            </div>

        </div>
    </div>
{/if}

<style>
    .eq-backdrop {
        position: fixed;
        inset: 0;
        z-index: 140;
        background: color-mix(in srgb, var(--bg-primary) 60%, transparent);
        display: flex;
        align-items: flex-end;
        justify-content: center;
        padding: 24px 20px calc(var(--footer-height) + 14px);
        animation: dp-fade-scale-in 170ms var(--ease-out-quart) both;
    }

    .eq-panel {
        width: min(640px, 94vw);
        background: var(--bg-primary);
        border: 1px solid var(--border-subtle);
        border-radius: var(--radius-lg);
        padding: 18px 20px;
        display: flex;
        flex-direction: column;
        gap: 16px;
        outline: none;
    }

    .eq-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
    }

    h2 {
        font-size: 17px;
        font-weight: 600;
        letter-spacing: -0.01em;
    }

    .eq-header-controls {
        display: flex;
        align-items: center;
        gap: 12px;
    }

    .enable-toggle {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        font-size: 12px;
        font-weight: 500;
        color: var(--text-secondary);
        cursor: pointer;
    }

    .enable-toggle :global(.dp-switch) {
        position: relative;
        width: 36px;
        height: 20px;
        border-radius: 999px;
        background: var(--bg-input);
        border: 1px solid var(--border-strong);
        padding: 2px;
        display: inline-flex;
        align-items: center;
        transition:
            background-color 180ms var(--ease-out-quart),
            border-color 180ms var(--ease-out-quart);
    }

    .enable-toggle :global(.dp-switch[data-state='checked']) {
        background: var(--accent-color);
        border-color: var(--accent-text);
    }

    .enable-toggle :global(.dp-switch-thumb) {
        display: block;
        width: 14px;
        height: 14px;
        border-radius: 50%;
        background: var(--text-secondary);
        transform: translateX(0);
        transition:
            transform 180ms var(--ease-out-quart),
            background-color 180ms var(--ease-out-quart);
    }

    .enable-toggle :global(.dp-switch[data-state='checked'] .dp-switch-thumb) {
        transform: translateX(16px);
        background: var(--color-on-accent);
    }

    .close-btn {
        width: 28px;
        height: 28px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .close-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .eq-toolbar {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
    }

    .preset-group {
        display: flex;
        align-items: center;
        gap: 8px;
    }

    .toolbar-label {
        font-size: 12px;
        color: var(--text-secondary);
    }

    .reset-btn {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        height: 30px;
        padding: 0 11px;
        border-radius: var(--radius-sm);
        color: var(--text-secondary);
        font-size: 13.5px;
    }

    .reset-btn:hover {
        color: var(--text-primary);
        background: var(--bg-hover);
    }

    .bands-stage {
        display: flex;
        align-items: stretch;
        gap: 8px;
        padding: 12px 0 4px;
        border-top: 1px solid var(--border-subtle);
        transition: opacity 180ms var(--ease-out-quart);
    }

    .bands-stage.disabled {
        opacity: 0.48;
    }

    .db-guides {
        display: flex;
        flex-direction: column;
        justify-content: space-between;
        padding: 20px 4px 20px 0;
        font-size: 11px;
        color: var(--text-muted);
        text-align: right;
        flex-shrink: 0;
    }

    .bands-grid {
        flex: 1;
        display: grid;
        grid-template-columns: repeat(10, 1fr);
        gap: 4px;
    }

    .band-col {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 6px;
    }

    .band-db {
        font-size: 11px;
        color: var(--text-muted);
        min-height: 15px;
    }

    .band-db.boosted {
        color: var(--accent-text);
        font-weight: 500;
    }

    .band-db.cut {
        color: var(--text-secondary);
    }

    .band-slider-wrap {
        height: 132px;
        display: flex;
        align-items: center;
        justify-content: center;
    }

    .band-slider-wrap :global(.eq-slider-root) {
        position: relative;
        display: flex;
        flex-direction: column;
        align-items: center;
        width: 24px;
        height: 126px;
        touch-action: none;
        cursor: pointer;
    }

    .eq-track {
        position: relative;
        width: 4px;
        height: 100%;
        border-radius: 999px;
        background: var(--border-strong);
        overflow: visible;
    }

    .eq-zero-tick {
        position: absolute;
        left: -4px;
        right: -4px;
        top: 50%;
        height: 1px;
        background: var(--border-strong);
        pointer-events: none;
    }

    .band-slider-wrap :global(.eq-range) {
        position: absolute;
        width: 100%;
        background: var(--accent-color);
        border-radius: 999px;
    }

    .band-slider-wrap :global(.eq-thumb) {
        display: block;
        width: 13px;
        height: 13px;
        border-radius: 50%;
        background: var(--text-primary);
        box-shadow: var(--shadow-sm);
        transition: transform 120ms var(--ease-out-quart);
    }

    .band-slider-wrap :global(.eq-thumb:hover),
    .band-slider-wrap :global(.eq-thumb:focus-visible) {
        transform: scale(1.2);
    }

    .band-freq {
        font-size: 11px;
        color: var(--text-muted);
    }

    @media (max-width: 768px) {
        .eq-backdrop {
            padding: 0;
            align-items: flex-end;
        }

        .eq-panel {
            width: 100%;
            max-height: 86vh;
            overflow-y: auto;
            border-radius: var(--radius-xl) var(--radius-xl) 0 0;
            border-left: none;
            border-right: none;
            border-bottom: none;
            padding: 16px 14px calc(18px + var(--safe-bottom));
            animation: dp-sheet-up 220ms var(--ease-out-quart) both;
        }

        .close-btn {
            width: 40px;
            height: 40px;
        }

        .reset-btn {
            min-height: 40px;
            padding: 0 14px;
        }

        .bands-stage {
            overflow-x: auto;
            padding: 14px 10px 12px;
        }

        .db-guides {
            display: none;
        }

        .bands-grid {
            display: flex;
            gap: 6px;
            min-width: max-content;
        }

        .band-col {
            width: 44px;
            flex-shrink: 0;
        }

        .band-slider-wrap {
            height: 160px;
        }

        .band-slider-wrap :global(.eq-slider-root) {
            width: 40px;
            height: 152px;
        }

        .eq-track {
            width: 6px;
        }

        .band-slider-wrap :global(.eq-thumb) {
            width: 20px;
            height: 20px;
        }
    }
</style>
