<script lang="ts">
    import { Select, Slider, Switch } from 'bits-ui';
    import { Check, ChevronDown, RotateCcw, SlidersVertical, X } from 'lucide-svelte';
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

    const presetItems = Object.keys(EQ_PRESETS).map((name) => ({ value: name, label: name }));

    let eq = $derived(appStore.equalizer);
    let crossfade = $derived(appStore.crossfadeSeconds);

    function toggleEnabled(checked: boolean) {
        void appStore.setEqualizer({
            ...eq,
            enabled: checked,
        });
    }

    function applyPreset(name: string) {
        const bands = EQ_PRESETS[name] ?? EQ_PRESETS.Flat;
        void appStore.setEqualizer({
            enabled: true,
            preset: name,
            bands: [...bands],
        });
    }

    function updateBand(index: number, value: number) {
        const nextBands = [...eq.bands];
        nextBands[index] = value;
        void appStore.setEqualizer({
            ...eq,
            enabled: true,
            preset: 'Custom',
            bands: nextBands,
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
            aria-label="10-Band Equalizer and Crossfade"
            tabindex="-1"
            onclick={(e) => e.stopPropagation()}
            onkeydown={(e) => {
                if (e.key === 'Escape') appStore.eqModalOpen = false;
            }}
        >
            <header class="eq-header">
                <div class="eq-title-wrap">
                    <SlidersVertical size={17} class="eq-glyph" />
                    <div>
                        <h2>Equalizer &amp; Audio</h2>
                        <p class="eq-sub">10-band parametric EQ and smooth track crossfade</p>
                    </div>
                </div>

                <div class="eq-header-controls">
                    <label class="enable-toggle">
                        <span>{eq.enabled ? 'On' : 'Off'}</span>
                        <Switch.Root
                            class="dp-switch"
                            checked={eq.enabled}
                            aria-label="Enable equalizer"
                            onCheckedChange={toggleEnabled}
                        >
                            <Switch.Thumb class="dp-switch-thumb" />
                        </Switch.Root>
                    </label>

                    <button
                        class="close-btn"
                        aria-label="Close equalizer"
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
                    <span class="toolbar-label">Preset</span>
                    <Select.Root
                        type="single"
                        value={EQ_PRESETS[eq.preset] ? eq.preset : 'Flat'}
                        items={presetItems}
                        onValueChange={(v) => applyPreset(v)}
                    >
                        <Select.Trigger class="dopamine-select-trigger" aria-label="EQ Preset">
                            <span>{eq.preset}</span>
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

                <button class="reset-btn" onclick={resetEq} title="Reset all bands to 0 dB">
                    <RotateCcw size={13} />
                    <span>Reset</span>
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
                        {@const val = eq.bands[idx] ?? 0}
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
                                >
                                    {#snippet children()}
                                        <span class="eq-track">
                                            <span class="eq-zero-tick"></span>
                                            <Slider.Range class="eq-range" />
                                        </span>
                                        <Slider.Thumb
                                            index={0}
                                            class="eq-thumb"
                                            aria-label={`${label} gain`}
                                        />
                                    {/snippet}
                                </Slider.Root>
                            </div>
                            <span class="band-freq tabular-num">{label}</span>
                        </div>
                    {/each}
                </div>
            </div>

            <div class="crossfade-section">
                <div class="crossfade-head">
                    <div>
                        <span class="cf-title">Crossfade</span>
                        <span class="cf-desc">Blend smoothly between consecutive tracks</span>
                    </div>
                    <span class="cf-readout tabular-num">
                        {crossfade === 0 ? 'Off' : `${crossfade}s`}
                    </span>
                </div>

                <Slider.Root
                    type="single"
                    class="cf-slider-root"
                    min={0}
                    max={10}
                    step={1}
                    value={crossfade}
                    onValueChange={(v) => void appStore.setCrossfade(v)}
                >
                    {#snippet children()}
                        <span class="cf-track">
                            <Slider.Range class="cf-range" />
                        </span>
                        <Slider.Thumb index={0} class="cf-thumb" aria-label="Crossfade duration" />
                    {/snippet}
                </Slider.Root>
            </div>
        </div>
    </div>
{/if}

<style>
    .eq-backdrop {
        position: fixed;
        inset: 0;
        z-index: 140;
        background: rgba(0, 0, 0, 0.48);
        display: flex;
        align-items: flex-end;
        justify-content: center;
        padding: 24px 20px calc(var(--footer-height) + 14px);
        animation: dp-fade-scale-in 170ms var(--ease-out-quart) both;
    }

    .eq-panel {
        width: min(640px, 94vw);
        background: var(--bg-elevated);
        border: 1px solid var(--border-strong);
        border-radius: var(--radius-lg);
        box-shadow: var(--shadow-lg);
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

    .eq-title-wrap {
        display: flex;
        align-items: center;
        gap: 10px;
    }

    .eq-title-wrap :global(.eq-glyph) {
        color: var(--accent-color);
        flex-shrink: 0;
    }

    h2 {
        font-size: 16px;
        font-weight: 500;
        letter-spacing: -0.01em;
    }

    .eq-sub {
        font-size: 11.5px;
        color: var(--text-muted);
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
        border-color: var(--accent-color);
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
        background: var(--bg-input);
        color: var(--text-secondary);
        font-size: 12px;
    }

    .reset-btn:hover {
        color: var(--text-primary);
        background: var(--bg-active);
    }

    .bands-stage {
        display: flex;
        align-items: stretch;
        gap: 8px;
        padding: 12px 12px 10px;
        border-radius: var(--radius-md);
        background: var(--bg-primary);
        border: 1px solid var(--border-subtle);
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
        font-size: 10px;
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
        font-size: 10.5px;
        color: var(--text-muted);
        min-height: 15px;
    }

    .band-db.boosted {
        color: var(--accent-color);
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
        border: 2px solid var(--accent-color);
        box-shadow: var(--shadow-sm);
        transition: transform 120ms var(--ease-out-quart);
    }

    .band-slider-wrap :global(.eq-thumb:hover),
    .band-slider-wrap :global(.eq-thumb:focus-visible) {
        transform: scale(1.2);
    }

    .band-freq {
        font-size: 10.5px;
        color: var(--text-muted);
    }

    .crossfade-section {
        display: flex;
        flex-direction: column;
        gap: 8px;
        padding-top: 12px;
        border-top: 1px solid var(--border-subtle);
    }

    .crossfade-head {
        display: flex;
        align-items: baseline;
        justify-content: space-between;
        gap: 10px;
    }

    .cf-title {
        font-size: 13px;
        font-weight: 500;
        color: var(--text-primary);
        margin-right: 8px;
    }

    .cf-desc {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .cf-readout {
        font-size: 12px;
        font-weight: 600;
        color: var(--accent-color);
    }

    .crossfade-section :global(.cf-slider-root) {
        position: relative;
        display: flex;
        align-items: center;
        width: 100%;
        height: 20px;
        touch-action: none;
        cursor: pointer;
    }

    .cf-track {
        position: relative;
        flex: 1;
        height: 4px;
        border-radius: 999px;
        background: var(--border-strong);
        overflow: hidden;
    }

    .crossfade-section :global(.cf-range) {
        position: absolute;
        height: 100%;
        background: var(--accent-color);
        border-radius: 999px;
    }

    .crossfade-section :global(.cf-thumb) {
        display: block;
        width: 13px;
        height: 13px;
        border-radius: 50%;
        background: var(--text-primary);
        border: 2px solid var(--accent-color);
        box-shadow: var(--shadow-sm);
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

        .crossfade-section :global(.cf-slider-root) {
            height: 36px;
        }

        .cf-track {
            height: 6px;
        }

        .crossfade-section :global(.cf-thumb) {
            width: 20px;
            height: 20px;
        }
    }
</style>
