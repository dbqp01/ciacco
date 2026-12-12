<script lang="ts">
    import { Select, Slider, Switch } from 'bits-ui';
    import { Check, ChevronDown, Loader2, RotateCcw, Search, Trash2, Upload, X } from 'lucide-svelte';
    import { tick } from 'svelte';
    import {
        getAutoEqProfile,
        importAutoEqProfile,
        isTauriRuntime,
        searchAutoEqModels,
        setEqualizerCmd,
    } from '../api';
    import { appStore } from '../stores/app.svelte';
    import type { AutoEqModel, EqSettings } from '../types';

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
    // Dragging only touches these local mirrors; the store/backend is written on commit.
    let bands = $state<number[]>(appStore.equalizer.bands.slice());
    let bassGain = $state(appStore.equalizer.bassGainDb);
    let bassFrequency = $state(appStore.equalizer.bassFrequencyHz);
    let balance = $state(appStore.equalizer.balance);

    let autoEqSearchOpen = $state(false);
    let searchQuery = $state('');
    let searchResults = $state<AutoEqModel[]>([]);
    let searching = $state(false);
    let loadingProfile = $state(false);
    let autoEqError = $state<string | null>(null);
    let searchTimer: ReturnType<typeof setTimeout> | null = null;
    let searchSeq = 0;
    let fileInput = $state<HTMLInputElement | null>(null);
    const tauri = isTauriRuntime();

    $effect(() => {
        bands = eq.bands.slice();
        bassGain = eq.bassGainDb;
        bassFrequency = eq.bassFrequencyHz;
        balance = eq.balance;
    });

    $effect(() => {
        if ((!autoEqSearchOpen || !appStore.eqModalOpen) && searchTimer) {
            clearTimeout(searchTimer);
            searchTimer = null;
        }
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
            e.preventDefault();
            e.stopPropagation();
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
            ...eq,
            enabled: true,
            preset: name,
            bands: [...presetBands],
        });
    }

    let previewEqRaf = 0;
    let pendingPreviewEq: EqSettings | null = null;

    function schedulePreviewEq(nextEq: EqSettings) {
        pendingPreviewEq = nextEq;
        if (previewEqRaf) return;
        previewEqRaf = requestAnimationFrame(() => {
            previewEqRaf = 0;
            const payload = pendingPreviewEq;
            pendingPreviewEq = null;
            if (payload) void setEqualizerCmd(payload, false);
        });
    }

    function updateBand(index: number, value: number) {
        const next = [...bands];
        while (next.length < 10) next.push(0);
        next[index] = value;
        bands = next;
        // Live audio preview coalesced to 1 IPC per frame; disk write happens in commitBands.
        schedulePreviewEq({ ...eq, enabled: true, preset: 'Custom', bands: next });
    }

    function commitBands() {
        if (previewEqRaf) {
            cancelAnimationFrame(previewEqRaf);
            previewEqRaf = 0;
            pendingPreviewEq = null;
        }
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

    function toggleAutoEq(checked: boolean) {
        void appStore.setEqualizer({ ...eq, autoEqEnabled: checked });
    }

    function toggleLoudness(checked: boolean) {
        void appStore.setEqualizer({ ...eq, loudness: checked });
    }

    function clearAutoEq() {
        void appStore.setEqualizer({ ...eq, autoEq: null, autoEqEnabled: false });
    }

    async function runSearch() {
        const query = searchQuery.trim();
        if (query.length < 2) {
            searchResults = [];
            return;
        }
        const seq = ++searchSeq;
        searching = true;
        autoEqError = null;
        try {
            const results = await searchAutoEqModels(query);
            // Ignore responses for a query the user already changed or cleared.
            if (seq === searchSeq && searchQuery.trim() === query) searchResults = results;
        } catch {
            if (seq === searchSeq && searchQuery.trim() === query) {
                searchResults = [];
                autoEqError = 'No se pudo cargar el índice de AutoEQ.';
            }
        } finally {
            if (seq === searchSeq) searching = false;
        }
    }

    function updateSearch(value: string) {
        searchQuery = value;
        if (searchTimer) clearTimeout(searchTimer);
        searchTimer = setTimeout(() => {
            searchTimer = null;
            void runSearch();
        }, 350);
    }

    function toggleSearch() {
        autoEqSearchOpen = !autoEqSearchOpen;
        autoEqError = null;
        if (autoEqSearchOpen) {
            searchQuery = '';
            searchResults = [];
        }
    }

    // Applies settings on top of the live slider mirrors so a profile arriving
    // mid-drag does not revert the uncommitted preview.
    function currentEq(overrides: Partial<EqSettings>): EqSettings {
        return {
            ...eq,
            bands: [...bands],
            bassGainDb: bassGain,
            bassFrequencyHz: bassFrequency,
            balance,
            ...overrides,
        };
    }

    async function selectAutoEqModel(model: AutoEqModel) {
        if (loadingProfile) return;
        loadingProfile = true;
        autoEqError = null;
        try {
            const profile = await getAutoEqProfile(model.path);
            await appStore.setEqualizer(currentEq({ autoEq: profile, autoEqEnabled: true }));
            autoEqSearchOpen = false;
            searchQuery = '';
            searchResults = [];
        } catch {
            autoEqError = 'No se pudo descargar el perfil.';
        } finally {
            loadingProfile = false;
        }
    }

    function triggerAutoEqImport() {
        if (!tauri || loadingProfile) return;
        autoEqError = null;
        fileInput?.click();
    }

    async function handleAutoEqFile(event: Event) {
        const input = event.currentTarget as HTMLInputElement;
        const file = input.files?.[0];
        input.value = '';
        if (!file || loadingProfile) return;
        if (file.size > 64 * 1024) {
            autoEqError = 'El perfil es demasiado grande.';
            return;
        }
        loadingProfile = true;
        autoEqError = null;
        try {
            const content = await file.text();
            const profile = await importAutoEqProfile(file.name, content);
            await appStore.setEqualizer(currentEq({ autoEq: profile, autoEqEnabled: true }));
            autoEqSearchOpen = false;
        } catch {
            autoEqError = 'No se pudo importar el archivo.';
        } finally {
            loadingProfile = false;
        }
    }

    function previewTone(partial: Partial<EqSettings>) {
        schedulePreviewEq(currentEq(partial));
    }

    function commitTone(partial: Partial<EqSettings>) {
        if (previewEqRaf) {
            cancelAnimationFrame(previewEqRaf);
            previewEqRaf = 0;
            pendingPreviewEq = null;
        }
        void appStore.setEqualizer(currentEq(partial));
    }

    let bandsStageEl = $state<HTMLDivElement | null>(null);
    let canScrollLeft = $state(false);
    let canScrollRight = $state(false);

    function syncBandScrollCue() {
        const el = bandsStageEl;
        if (!el) {
            canScrollLeft = false;
            canScrollRight = false;
            return;
        }
        canScrollLeft = el.scrollLeft > 4;
        canScrollRight = el.scrollLeft + el.clientWidth < el.scrollWidth - 4;
    }

    $effect(() => {
        if (!appStore.eqModalOpen) return;
        void tick().then(syncBandScrollCue);
    });

    function formatDb(v: number): string {
        if (v > 0) return `+${v.toFixed(v % 1 === 0 ? 0 : 1)}`;
        if (v < 0) return v.toFixed(v % 1 === 0 ? 0 : 1);
        return '0';
    }

    function balanceLabel(value: number): string {
        if (Math.abs(value) < 0.01) return 'Centro';
        const pct = Math.round(Math.abs(value) * 100);
        return value < 0 ? `${pct}% L` : `${pct}% R`;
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

            <section class="autoeq-section" aria-label="AutoEQ">
                <div class="autoeq-head">
                    <div class="autoeq-identity">
                        <span class="auto-label">AutoEQ</span>
                        <span class="auto-profile" class:muted={!eq.autoEq}>
                            {eq.autoEq?.name ?? 'Sin perfil'}
                        </span>
                        {#if eq.autoEq}
                            <span class="auto-preamp tabular-num">
                                {formatDb(eq.autoEq.preampDb)} dB preamp
                            </span>
                        {/if}
                    </div>

                    <div class="autoeq-actions">
                        <button
                            class="icon-btn"
                            onclick={toggleSearch}
                            aria-label="Buscar perfiles AutoEQ"
                            aria-expanded={autoEqSearchOpen}
                            title="Buscar online"
                        >
                            <Search size={14} />
                        </button>
                        <button
                            class="icon-btn"
                            onclick={triggerAutoEqImport}
                            disabled={!tauri || loadingProfile}
                            aria-label="Importar archivo AutoEQ"
                            title="Importar .txt"
                        >
                            <Upload size={14} />
                        </button>
                        <input
                            class="auto-file-input"
                            bind:this={fileInput}
                            type="file"
                            accept=".txt,text/plain"
                            tabindex="-1"
                            aria-hidden="true"
                            onchange={handleAutoEqFile}
                        />
                        {#if eq.autoEq}
                            <button
                                class="icon-btn"
                                onclick={clearAutoEq}
                                aria-label="Quitar perfil AutoEQ"
                                title="Quitar perfil"
                            >
                                <Trash2 size={14} />
                            </button>
                        {/if}

                        <label class="enable-toggle auto-enable">
                            <span>{eq.autoEqEnabled ? 'Activo' : 'Inactivo'}</span>
                            <Switch.Root
                                class="dp-switch"
                                checked={eq.autoEqEnabled}
                                disabled={!eq.autoEq}
                                aria-label="Activar AutoEQ"
                                onCheckedChange={toggleAutoEq}
                            >
                                <Switch.Thumb class="dp-switch-thumb" />
                            </Switch.Root>
                        </label>
                    </div>
                </div>

                {#if autoEqError && !autoEqSearchOpen}
                    <p class="auto-error">{autoEqError}</p>
                {/if}

                {#if autoEqSearchOpen}
                    <div class="autoeq-search">
                        <div class="search-row">
                            <Search size={14} class="search-icon" />
                            <input
                                class="autoeq-input"
                                type="text"
                                placeholder="Buscar audífonos (p. ej. HD 650)"
                                aria-label="Buscar modelos AutoEQ"
                                value={searchQuery}
                                oninput={(e) => updateSearch(e.currentTarget.value)}
                            />
                            {#if searching}
                                <Loader2 size={14} class="spin" />
                            {/if}
                        </div>

                        {#if !tauri}
                            <p class="auto-hint">El buscador solo está disponible en la app.</p>
                        {:else if autoEqError}
                            <p class="auto-error">{autoEqError}</p>
                        {:else if searchResults.length > 0}
                            <ul class="auto-results">
                                {#each searchResults as model (model.path)}
                                    <li>
                                        <button
                                            class="auto-result"
                                            disabled={loadingProfile}
                                            onclick={() => selectAutoEqModel(model)}
                                        >
                                            {model.name}
                                        </button>
                                    </li>
                                {/each}
                            </ul>
                        {:else if !searching && searchQuery.trim().length >= 2}
                            <p class="auto-hint">Sin resultados.</p>
                        {/if}
                    </div>
                {/if}
            </section>

            <div class="eq-toolbar">
                <div class="preset-group">
                    <span class="toolbar-label">Ajuste</span>
                    <Select.Root
                        type="single"
                        value={eq.preset}
                        items={presetItems}
                        onValueChange={(v) => applyPreset(v)}
                    >
                        <Select.Trigger class="ciacco-select-trigger" aria-label="Ajuste del ecualizador">
                            <span>{PRESET_LABELS[eq.preset] ?? eq.preset}</span>
                            <ChevronDown size={13} />
                        </Select.Trigger>
                        <Select.Portal>
                            <Select.Content class="ciacco-menu-content" sideOffset={4} align="start">
                                {#each presetItems as item (item.value)}
                                    <Select.Item
                                        value={item.value}
                                        label={item.label}
                                        class="ciacco-menu-item"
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

            <div
                bind:this={bandsStageEl}
                class="bands-stage"
                class:disabled={!eq.enabled}
                class:can-scroll-left={canScrollLeft}
                class:can-scroll-right={canScrollRight}
                onscroll={syncBandScrollCue}
            >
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

            <div class="tone-section">
                <div class="tone-row">
                    <div class="tone-label">
                        <span>Bass Tuner</span>
                        <span class="tone-value tabular-num">
                            {formatDb(bassGain)} dB · {Math.round(bassFrequency)} Hz
                        </span>
                    </div>
                    <div class="tone-sliders">
                        <Slider.Root
                            type="single"
                            class="tone-slider"
                            min={-12}
                            max={12}
                            step={1}
                            value={bassGain}
                            onValueChange={(v) => {
                                bassGain = v;
                                previewTone({ bassGainDb: v });
                            }}
                            onValueCommit={(v) => commitTone({ bassGainDb: v })}
                        >
                            {#snippet children()}
                                <span class="tone-track"><Slider.Range class="tone-range" /></span>
                                <Slider.Thumb
                                    index={0}
                                    class="tone-thumb"
                                    aria-label="Ganancia del Bass Tuner"
                                />
                            {/snippet}
                        </Slider.Root>
                        <Slider.Root
                            type="single"
                            class="tone-slider"
                            min={40}
                            max={250}
                            step={5}
                            value={bassFrequency}
                            onValueChange={(v) => {
                                bassFrequency = v;
                                previewTone({ bassFrequencyHz: v });
                            }}
                            onValueCommit={(v) => commitTone({ bassFrequencyHz: v })}
                        >
                            {#snippet children()}
                                <span class="tone-track"><Slider.Range class="tone-range" /></span>
                                <Slider.Thumb
                                    index={0}
                                    class="tone-thumb"
                                    aria-label="Frecuencia del Bass Tuner"
                                />
                            {/snippet}
                        </Slider.Root>
                    </div>
                </div>

                <div class="tone-row">
                    <div class="tone-label">
                        <span>Balance</span>
                        <span class="tone-value tabular-num">{balanceLabel(balance)}</span>
                    </div>
                    <div class="tone-sliders">
                        <Slider.Root
                            type="single"
                            class="tone-slider"
                            min={-1}
                            max={1}
                            step={0.05}
                            value={balance}
                            onValueChange={(v) => {
                                balance = v;
                                previewTone({ balance: v });
                            }}
                            onValueCommit={(v) => commitTone({ balance: v })}
                        >
                            {#snippet children()}
                                <span class="tone-track"><Slider.Range class="tone-range" /></span>
                                <Slider.Thumb
                                    index={0}
                                    class="tone-thumb"
                                    aria-label="Balance izquierda derecha"
                                />
                            {/snippet}
                        </Slider.Root>
                    </div>
                </div>

                <div class="tone-row">
                    <div class="tone-label">
                        <span>Sonoridad</span>
                        <span class="tone-value">Graves y agudos a bajo volumen</span>
                    </div>
                    <div class="tone-sliders">
                        <label class="enable-toggle">
                            <span>{eq.loudness ? 'Activa' : 'Inactiva'}</span>
                            <Switch.Root
                                class="dp-switch"
                                checked={eq.loudness}
                                aria-label="Compensación de sonoridad"
                                onCheckedChange={toggleLoudness}
                            >
                                <Switch.Thumb class="dp-switch-thumb" />
                            </Switch.Root>
                        </label>
                    </div>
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
        max-height: calc(100vh - var(--footer-height) - 38px);
        overflow-y: auto;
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

    .autoeq-section {
        display: flex;
        flex-direction: column;
        gap: 8px;
        padding-bottom: 12px;
        border-bottom: 1px solid var(--border-subtle);
    }

    .autoeq-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
    }

    .autoeq-identity {
        display: flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
    }

    .auto-label {
        flex-shrink: 0;
        font-size: 11.5px;
        font-weight: 600;
        letter-spacing: 0.08em;
        text-transform: uppercase;
        color: var(--text-muted);
    }

    .auto-profile {
        overflow: hidden;
        font-size: 13px;
        font-weight: 500;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .auto-profile.muted {
        color: var(--text-secondary);
        font-weight: 400;
    }

    .auto-preamp {
        flex-shrink: 0;
        font-size: 11px;
        color: var(--text-muted);
    }

    .autoeq-actions {
        display: flex;
        flex-shrink: 0;
        align-items: center;
        gap: 4px;
    }

    .icon-btn {
        width: 28px;
        height: 28px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .icon-btn:hover:not(:disabled) {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .icon-btn:disabled {
        opacity: 0.4;
        cursor: default;
    }

    .auto-enable {
        margin-left: 6px;
    }

    .autoeq-search {
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 6px;
        background: var(--bg-input);
        border: 1px solid var(--border-subtle);
        border-radius: var(--radius-md);
    }

    .autoeq-search:focus-within {
        border-color: var(--accent-text);
        box-shadow: 0 0 0 2px var(--accent-ring);
    }

    .search-row {
        display: flex;
        align-items: center;
        gap: 6px;
        padding: 0 4px;
    }

    :global(.search-icon) {
        flex-shrink: 0;
        color: var(--text-muted);
    }

    .autoeq-input {
        flex: 1;
        min-width: 0;
        height: 30px;
        background: transparent;
        border: none;
        outline: none;
        color: var(--text-primary);
        font: inherit;
        font-size: 13px;
    }

    .autoeq-input::placeholder {
        color: var(--text-muted);
    }

    .auto-results {
        list-style: none;
        margin: 0;
        padding: 0;
        max-height: 180px;
        overflow-y: auto;
    }

    .auto-result {
        width: 100%;
        padding: 7px 8px;
        border-radius: var(--radius-sm);
        text-align: left;
        font-size: 13px;
        color: var(--text-primary);
    }

    .auto-result:hover:not(:disabled) {
        background: var(--bg-hover);
    }

    .auto-result:disabled {
        opacity: 0.5;
        cursor: default;
    }

    .auto-hint,
    .auto-error {
        margin: 0;
        padding: 2px 6px 4px;
        font-size: 12px;
    }

    .auto-hint {
        color: var(--text-muted);
    }

    .auto-error {
        color: var(--color-danger-text);
    }

    .auto-file-input {
        position: absolute;
        width: 1px;
        height: 1px;
        opacity: 0;
        pointer-events: none;
    }

    :global(.spin) {
        color: var(--text-muted);
        animation: dp-auto-spin 0.9s linear infinite;
    }

    @keyframes dp-auto-spin {
        to {
            transform: rotate(360deg);
        }
    }

    .tone-section {
        display: flex;
        flex-direction: column;
        gap: 10px;
        padding-top: 4px;
        border-top: 1px solid var(--border-subtle);
    }

    .tone-row {
        display: grid;
        grid-template-columns: 130px minmax(0, 1fr);
        align-items: center;
        gap: 12px;
    }

    .tone-label {
        display: flex;
        flex-direction: column;
        gap: 2px;
        font-size: 12px;
        font-weight: 500;
        color: var(--text-secondary);
    }

    .tone-value {
        font-size: 11px;
        font-weight: 400;
        color: var(--text-muted);
    }

    .tone-sliders {
        display: flex;
        align-items: center;
        gap: 14px;
        min-width: 0;
    }

    .tone-sliders :global(.tone-slider) {
        position: relative;
        flex: 1;
        min-width: 0;
        height: 24px;
        display: flex;
        align-items: center;
        touch-action: none;
        cursor: pointer;
    }

    .tone-sliders :global(.tone-track) {
        position: relative;
        width: 100%;
        height: 4px;
        border-radius: 999px;
        background: var(--border-strong);
        overflow: visible;
    }

    .tone-sliders :global(.tone-range) {
        position: absolute;
        height: 100%;
        background: var(--accent-color);
        border-radius: 999px;
    }

    .tone-sliders :global(.tone-thumb) {
        display: block;
        width: 13px;
        height: 13px;
        border-radius: 50%;
        background: var(--text-primary);
        box-shadow: var(--shadow-sm);
        transition: transform 120ms var(--ease-out-quart);
    }

    .tone-sliders :global(.tone-thumb:hover),
    .tone-sliders :global(.tone-thumb:focus-visible) {
        transform: scale(1.2);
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
            width: 44px;
            height: 44px;
        }

        .reset-btn {
            min-height: 44px;
            padding: 0 16px;
        }

        .autoeq-head {
            flex-wrap: wrap;
            align-items: flex-start;
        }

        .autoeq-actions {
            flex-wrap: wrap;
        }

        .icon-btn {
            width: 44px;
            height: 44px;
        }

        .auto-enable {
            min-height: 44px;
        }

        .enable-toggle {
            min-height: 44px;
        }

        .enable-toggle :global(.dp-switch) {
            width: 44px;
            height: 26px;
        }

        .enable-toggle :global(.dp-switch-thumb) {
            width: 20px;
            height: 20px;
        }

        .enable-toggle :global(.dp-switch[data-state='checked'] .dp-switch-thumb) {
            transform: translateX(18px);
        }

        .tone-row {
            grid-template-columns: 1fr;
            gap: 4px;
        }

        .tone-label {
            flex-direction: row;
            align-items: baseline;
            justify-content: space-between;
        }

        .tone-sliders :global(.tone-slider) {
            height: 44px;
        }

        .tone-sliders :global(.tone-thumb) {
            width: 18px;
            height: 18px;
        }

        .bands-stage {
            overflow-x: auto;
            padding: 14px 10px 12px;
        }

        .bands-stage.can-scroll-right {
            -webkit-mask-image: linear-gradient(to right, #000 0, #000 calc(100% - 28px), transparent 100%);
            mask-image: linear-gradient(to right, #000 0, #000 calc(100% - 28px), transparent 100%);
        }

        .bands-stage.can-scroll-left {
            -webkit-mask-image: linear-gradient(to right, transparent 0, #000 28px, #000 100%);
            mask-image: linear-gradient(to right, transparent 0, #000 28px, #000 100%);
        }

        .bands-stage.can-scroll-left.can-scroll-right {
            -webkit-mask-image: linear-gradient(
                to right,
                transparent 0,
                #000 28px,
                #000 calc(100% - 28px),
                transparent 100%
            );
            mask-image: linear-gradient(
                to right,
                transparent 0,
                #000 28px,
                #000 calc(100% - 28px),
                transparent 100%
            );
        }

        .db-guides {
            display: none;
        }

        .bands-grid {
            display: flex;
            gap: 6px;
            min-width: max-content;
            padding-right: 12px;
        }

        .band-col {
            width: 44px;
            flex-shrink: 0;
        }

        .band-slider-wrap {
            height: 160px;
        }

        .band-slider-wrap :global(.eq-slider-root) {
            width: 44px;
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
