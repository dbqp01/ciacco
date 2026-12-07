<script lang="ts">
    import { Select, Slider, Switch } from 'bits-ui';
    import { onDestroy } from 'svelte';
    import { ArrowLeft, Check, ChevronDown, ChevronRight, FolderPlus, Trash2 } from 'lucide-svelte';
    import { pickFolder } from '../api';
    import { THEME_PRESETS } from '../color';
    import FolderPickerModal from '../components/FolderPickerModal.svelte';
    import { isAndroidUA } from '../mobile';
    import { appStore } from '../stores/app.svelte';
    import type { CoverStyle, NowPlayingBackdropMode, ReplayGainMode } from '../types';

    interface Props {
        onClose?: () => void;
    }

    let { onClose }: Props = $props();

    let crossfadeDraft = $state(appStore.crossfadeSeconds);
    // Follow settings that arrive after mount; dragging only writes the draft, not the store.
    $effect(() => {
        crossfadeDraft = appStore.crossfadeSeconds;
    });
    let newFolderPath = $state('');
    let pickerOpen = $state(false);
    let showManualPath = $state(false);

    // Android back closes the folder picker modal (rendered at every width) first.
    const viewBack = (): boolean => {
        if (!pickerOpen) return false;
        pickerOpen = false;
        return true;
    };
    appStore.registerViewBack(viewBack);
    onDestroy(() => appStore.clearViewBack(viewBack));

    // User-pickable accent values (data, not styling).
    const accentSwatches = [
        '#ededed',
        '#6260e3',
        '#f0266f',
        '#f5004a',
        '#f78f1e',
        '#10b981',
        '#3fdcdd',
        '#88c0d0',
    ];

    const themeItems: { value: 'dark' | 'light' | 'system'; label: string }[] = [
        { value: 'dark', label: 'Oscuro' },
        { value: 'light', label: 'Claro' },
        { value: 'system', label: 'Sistema' },
    ];

    const backdropItems: { value: NowPlayingBackdropMode; label: string }[] = [
        { value: 'blurred', label: 'Portada difuminada' },
        { value: 'gradient', label: 'Color ambiente' },
        { value: 'solid', label: 'Sólido' },
    ];

    const coverStyleItems: { value: CoverStyle; label: string }[] = [
        { value: 'rounded', label: 'Redondeadas' },
        { value: 'square', label: 'Cuadradas' },
    ];

    const replayGainItems: { value: ReplayGainMode; label: string }[] = [
        { value: 'off', label: 'Desactivado' },
        { value: 'track', label: 'Por canción' },
        { value: 'album', label: 'Por álbum' },
    ];

    let backdropLabel = $derived(
        backdropItems.find((i) => i.value === appStore.nowPlayingBackdrop)?.label ?? 'Portada difuminada',
    );
    let coverStyleLabel = $derived(
        coverStyleItems.find((i) => i.value === appStore.coverStyle)?.label ?? 'Redondeadas',
    );
    let replayGainLabel = $derived(
        replayGainItems.find((i) => i.value === (appStore.settings.replayGainMode ?? 'off'))
            ?.label ?? 'Desactivado',
    );
    let presetName = $derived(THEME_PRESETS.find((p) => p.id === appStore.themePresetId)?.name ?? '');

    async function handleAddFolder(e: Event) {
        e.preventDefault();
        if (!newFolderPath.trim()) return;
        const p = newFolderPath.trim();
        newFolderPath = '';
        showManualPath = false;
        await appStore.addMusicFolder(p);
    }

    async function handleBrowseFolder() {
        const picked = await pickFolder();
        if (picked.useModal) {
            pickerOpen = true;
            return;
        }
        if (picked.path) await appStore.addMusicFolder(picked.path);
    }
</script>

{#snippet toggle(checked: boolean, label: string, onChange: (v: boolean) => void)}
    <Switch.Root class="st-switch" {checked} aria-label={label} onCheckedChange={onChange}>
        <Switch.Thumb class="st-switch-thumb" />
    </Switch.Root>
{/snippet}

{#snippet picker(
    value: string,
    items: { value: string; label: string }[],
    current: string,
    label: string,
    onChange: (v: string) => void,
)}
    <Select.Root type="single" {value} {items} onValueChange={onChange}>
        <Select.Trigger class="st-select" aria-label={label}>
            <span>{current}</span>
            <ChevronDown size={14} />
        </Select.Trigger>
        <Select.Portal>
            <Select.Content class="dafhi-menu-content" sideOffset={4} align="end">
                {#each items as item (item.value)}
                    <Select.Item value={item.value} label={item.label} class="dafhi-menu-item">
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
{/snippet}

<section class="settings-view">
    <div class="settings-inner">
        <header class="settings-head">
            {#if onClose}
                <button class="back-btn" onclick={onClose} aria-label="Volver a la biblioteca">
                    <ArrowLeft size={16} />
                </button>
            {/if}
            <h1>Ajustes</h1>
        </header>

        <section class="group" aria-labelledby="g-apariencia">
            <h2 id="g-apariencia" class="group-title">Apariencia</h2>
            <div class="group-surface">
                <div class="row">
                    <span class="row-label">Tema</span>
                    <div class="segmented" role="radiogroup" aria-label="Tema">
                        {#each themeItems as item (item.value)}
                            {@const on = appStore.settings.theme === item.value}
                            <button
                                role="radio"
                                aria-checked={on}
                                class:on
                                onclick={() => void appStore.updateSettings({ theme: item.value })}
                            >
                                {item.label}
                            </button>
                        {/each}
                    </div>
                </div>

                <div class="row">
                    <div class="row-text">
                        <span class="row-label">Paleta</span>
                        <span class="row-hint">{presetName}</span>
                    </div>
                    <div class="dots" role="radiogroup" aria-label="Paleta">
                        {#each THEME_PRESETS as preset (preset.id)}
                            {@const on = appStore.themePresetId === preset.id}
                            <button
                                class="dot"
                                class:on
                                role="radio"
                                aria-checked={on}
                                aria-label={preset.name}
                                title={preset.name}
                                onclick={() => appStore.setThemePreset(preset.id)}
                            >
                                <span style="background:{preset.primaryColor}"></span>
                            </button>
                        {/each}
                    </div>
                </div>

                <div class="row">
                    <div class="row-text">
                        <span class="row-label">Color del álbum</span>
                        <span class="row-hint">El acento sigue la portada que suena</span>
                    </div>
                    {@render toggle(appStore.settings.followAlbumCoverColor, 'Color del álbum', (v) =>
                        void appStore.updateSettings({ followAlbumCoverColor: v }),
                    )}
                </div>

                <div class="row">
                    <span class="row-label">Color de respaldo</span>
                    <div class="dots" role="radiogroup" aria-label="Color de respaldo">
                        {#each accentSwatches as hex (hex)}
                            {@const on = appStore.settings.accentColor.toLowerCase() === hex}
                            <button
                                class="dot"
                                class:on
                                role="radio"
                                aria-checked={on}
                                aria-label={`Color ${hex}`}
                                onclick={() => void appStore.updateSettings({ accentColor: hex })}
                            >
                                <span style="background:{hex}"></span>
                            </button>
                        {/each}
                    </div>
                </div>

                <div class="row">
                    <span class="row-label">Fondo de reproducción</span>
                    {@render picker(
                        appStore.nowPlayingBackdrop,
                        backdropItems,
                        backdropLabel,
                        'Fondo de reproducción',
                        (v) => appStore.setNowPlayingBackdrop(v as NowPlayingBackdropMode),
                    )}
                </div>

                <div class="row">
                    <span class="row-label">Estilo de portadas</span>
                    {@render picker(
                        appStore.coverStyle,
                        coverStyleItems,
                        coverStyleLabel,
                        'Estilo de portadas',
                        (v) => appStore.setCoverStyle(v as CoverStyle),
                    )}
                </div>
            </div>
        </section>

        <section class="group" aria-labelledby="g-sonido">
            <h2 id="g-sonido" class="group-title">Sonido</h2>
            <div class="group-surface">
                <button class="row row-link" onclick={() => (appStore.eqModalOpen = true)}>
                    <span class="row-label">Ecualizador</span>
                    <span class="row-value">
                        {appStore.equalizer.enabled ? 'Activado' : 'Desactivado'}
                        <ChevronRight size={16} />
                    </span>
                </button>

                <div class="row row-stack">
                    <div class="row-line">
                        <span class="row-label">Fundido entre canciones</span>
                        <span class="row-value tabular-num">
                            {crossfadeDraft === 0 ? 'Desactivado' : `${crossfadeDraft} s`}
                        </span>
                    </div>
                    <Slider.Root
                        type="single"
                        class="st-slider"
                        min={0}
                        max={10}
                        step={1}
                        value={crossfadeDraft}
                        onValueChange={(v) => (crossfadeDraft = v)}
                        onValueCommit={(v) => void appStore.setCrossfade(v)}
                    >
                        {#snippet children()}
                            <span class="st-track"><Slider.Range class="st-range" /></span>
                            <Slider.Thumb index={0} class="st-thumb" aria-label="Duración del fundido" />
                        {/snippet}
                    </Slider.Root>
                </div>

                <div class="row">
                    <div class="row-text">
                        <span class="row-label">Reproducción sin pausas</span>
                        <span class="row-hint">Precarga la siguiente canción de la cola</span>
                    </div>
                    {@render toggle(appStore.settings.gaplessPlayback, 'Reproducción sin pausas', (v) =>
                        void appStore.updateSettings({ gaplessPlayback: v }),
                    )}
                </div>

                <div class="row">
                    <div class="row-text">
                        <span class="row-label">Normalizar volumen</span>
                        <span class="row-hint">ReplayGain</span>
                    </div>
                    {@render picker(
                        appStore.settings.replayGainMode ?? 'off',
                        replayGainItems,
                        replayGainLabel,
                        'Normalizar volumen',
                        (v) => void appStore.updateSettings({ replayGainMode: v as ReplayGainMode }),
                    )}
                </div>
            </div>
        </section>

        <section class="group" aria-labelledby="g-biblioteca">
            <h2 id="g-biblioteca" class="group-title">Biblioteca</h2>
            <div class="group-surface">
                {#each appStore.folders as folder (folder.id)}
                    <div class="row">
                        <span class="row-label folder-path truncate" title={folder.path}>{folder.path}</span>
                        <button
                            class="icon-btn danger"
                            aria-label={`Quitar ${folder.path}`}
                            title={appStore.isIndexing ? 'No se puede quitar mientras se escanea' : 'Quitar carpeta'}
                            disabled={appStore.isIndexing}
                            onclick={() => void appStore.removeMusicFolder(folder.id)}
                        >
                            <Trash2 size={16} />
                        </button>
                    </div>
                {:else}
                    <div class="row">
                        <span class="row-hint">Aún no agregaste carpetas de música</span>
                    </div>
                {/each}

                <button class="row row-link action" onclick={() => void handleBrowseFolder()}>
                    <span class="row-label">Agregar carpeta</span>
                    <FolderPlus size={16} />
                </button>

                {#if showManualPath}
                    <form class="row folder-form" onsubmit={handleAddFolder}>
                        <input
                            type="text"
                            class="text-input"
                            placeholder="Ruta, p. ej. /storage/emulated/0/Music"
                            aria-label="Ruta de la carpeta"
                            bind:value={newFolderPath}
                        />
                        <button type="submit" class="text-btn" disabled={!newFolderPath.trim()}>Agregar</button>
                    </form>
                {:else}
                    <button class="row row-link" onclick={() => (showManualPath = true)}>
                        <span class="row-label muted">Escribir una ruta</span>
                    </button>
                {/if}

                <button
                    class="row row-link"
                    disabled={appStore.isIndexing}
                    onclick={() => void appStore.reindexLibrary()}
                >
                    <div class="row-text">
                        <span class="row-label">Volver a escanear</span>
                        {#if appStore.statusMessage}
                            <span class="row-hint" aria-live="polite">{appStore.statusMessage}</span>
                        {/if}
                    </div>
                    <span class="row-value">{appStore.isIndexing ? 'Escaneando…' : ''}</span>
                </button>
            </div>
        </section>

        <section class="group" aria-labelledby="g-integraciones">
            <h2 id="g-integraciones" class="group-title">Integraciones</h2>
            <div class="group-surface">
                {#if !isAndroidUA}
                    <div class="row">
                        <div class="row-text">
                            <span class="row-label">Discord</span>
                            <span class="row-hint">Muestra lo que estás escuchando</span>
                        </div>
                        {@render toggle(appStore.settings.enableDiscordRichPresence, 'Discord', (v) =>
                            void appStore.updateSettings({ enableDiscordRichPresence: v }),
                        )}
                    </div>
                {/if}

                <div class="row">
                    <div class="row-text">
                        <span class="row-label">Descargar letras</span>
                        <span class="row-hint">Desde LRCLIB, si no hay letra local</span>
                    </div>
                    {@render toggle(appStore.settings.downloadLyricsOnline, 'Descargar letras', (v) =>
                        void appStore.updateSettings({ downloadLyricsOnline: v }),
                    )}
                </div>

                <div class="row">
                    <div class="row-text">
                        <span class="row-label">Guardar letras como .lrc</span>
                        <span class="row-hint">Junto al archivo de audio</span>
                    </div>
                    {@render toggle(appStore.settings.saveLyricsToLrc, 'Guardar letras como .lrc', (v) =>
                        void appStore.updateSettings({ saveLyricsToLrc: v }),
                    )}
                </div>

                <div class="row">
                    <div class="row-text">
                        <span class="row-label">Información de artistas</span>
                        <span class="row-hint">Fotos, biografía y artistas similares</span>
                    </div>
                    {@render toggle(appStore.settings.downloadArtistInformation, 'Información de artistas', (v) =>
                        void appStore.updateSettings({ downloadArtistInformation: v }),
                    )}
                </div>
            </div>
        </section>
    </div>
</section>

<FolderPickerModal
    open={pickerOpen}
    onSelect={(path) => {
        void appStore.addMusicFolder(path);
    }}
    onClose={() => {
        pickerOpen = false;
    }}
/>

<style>
    .settings-view {
        height: 100%;
        width: 100%;
        min-width: 0;
        overflow-y: auto;
        overflow-x: clip;
        padding: 24px 28px 48px;
        background: transparent;
    }

    .settings-inner {
        max-width: 640px;
        margin: 0 auto;
        display: flex;
        flex-direction: column;
        gap: 28px;
    }

    .settings-head {
        display: flex;
        align-items: center;
        gap: 8px;
    }

    h1 {
        font-size: 24px;
        font-weight: 600;
        letter-spacing: -0.01em;
    }

    .back-btn {
        width: 32px;
        height: 32px;
        margin-left: -6px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .back-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .group {
        display: flex;
        flex-direction: column;
        gap: 8px;
    }

    .group-title {
        font-size: 13.5px;
        font-weight: 400;
        color: var(--text-muted);
        padding-left: 16px;
    }

    .group-surface {
        background: var(--bg-elevated);
        border-radius: var(--radius-lg);
        overflow: hidden;
    }

    .row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
        width: 100%;
        min-height: 48px;
        padding: 8px 16px;
        text-align: left;
        color: var(--text-primary);
        box-shadow: inset 0 -1px 0 var(--border-subtle);
    }

    .row:last-child {
        box-shadow: none;
    }

    .row-link {
        transition: background-color var(--dur-fast) var(--ease-out-quart);
    }

    .row-link:hover:not(:disabled) {
        background: var(--bg-hover);
    }

    .row-link:disabled {
        cursor: default;
    }

    .row-link.action {
        color: var(--accent-text);
    }

    .row-link.action .row-label {
        color: inherit;
    }

    .row-text {
        display: flex;
        flex-direction: column;
        gap: 2px;
        min-width: 0;
    }

    .row-label {
        font-size: 15px;
        min-width: 0;
    }

    .row-label.muted {
        color: var(--text-secondary);
    }

    .row-hint {
        font-size: 12px;
        color: var(--text-muted);
    }

    .row-value {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        font-size: 13.5px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .row-stack {
        flex-direction: column;
        align-items: stretch;
        gap: 6px;
        padding-top: 12px;
        padding-bottom: 10px;
    }

    .row-line {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
    }

    .folder-path {
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    /* Theme segmented control */
    .segmented {
        display: inline-flex;
        padding: 2px;
        border-radius: var(--radius-sm);
        background: var(--bg-input);
        flex-shrink: 0;
    }

    .segmented button {
        height: 28px;
        padding: 0 12px;
        border-radius: calc(var(--radius-sm) - 2px);
        font-size: 13.5px;
        color: var(--text-secondary);
        transition:
            background-color var(--dur-fast) var(--ease-out-quart),
            color var(--dur-fast) var(--ease-out-quart);
    }

    .segmented button.on {
        background: var(--bg-active);
        color: var(--text-primary);
    }

    /* Circle swatches */
    .dots {
        display: flex;
        flex-wrap: wrap;
        justify-content: flex-end;
        gap: 2px;
    }

    .dot {
        width: 30px;
        height: 30px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        border: 2px solid transparent;
        transition: border-color var(--dur-fast) var(--ease-out-quart);
    }

    .dot span {
        width: 20px;
        height: 20px;
        border-radius: 50%;
    }

    .dot.on {
        border-color: var(--text-primary);
    }

    /* Select trigger as quiet inline value */
    .row :global(.st-select) {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        height: 32px;
        padding: 0 4px 0 8px;
        margin-right: -4px;
        border-radius: var(--radius-sm);
        font-size: 13.5px;
        color: var(--text-secondary);
        flex-shrink: 0;
    }

    .row :global(.st-select:hover) {
        color: var(--text-primary);
        background: var(--bg-hover);
    }

    /* Switch */
    .row :global(.st-switch) {
        width: 44px;
        height: 26px;
        padding: 2px;
        border-radius: 999px;
        background: var(--bg-active);
        display: inline-flex;
        align-items: center;
        flex-shrink: 0;
        transition: background-color var(--dur-fast) var(--ease-out-quart);
    }

    .row :global(.st-switch[data-state='checked']) {
        background: var(--accent-color);
    }

    .row :global(.st-switch-thumb) {
        display: block;
        width: 22px;
        height: 22px;
        border-radius: 50%;
        background: var(--text-primary);
        transition: transform var(--dur-fast) var(--ease-out-quart);
    }

    .row :global(.st-switch[data-state='checked'] .st-switch-thumb) {
        transform: translateX(18px);
        background: var(--color-on-accent);
    }

    /* Slider */
    .row :global(.st-slider) {
        position: relative;
        display: flex;
        align-items: center;
        width: 100%;
        height: 28px;
        touch-action: none;
        cursor: pointer;
    }

    .st-track {
        position: relative;
        flex: 1;
        height: 4px;
        border-radius: 999px;
        background: var(--bg-active);
        overflow: hidden;
    }

    .row :global(.st-range) {
        position: absolute;
        height: 100%;
        background: var(--accent-color);
    }

    .row :global(.st-thumb) {
        display: block;
        width: 18px;
        height: 18px;
        border-radius: 50%;
        background: var(--text-primary);
        box-shadow: var(--shadow-sm);
    }

    .icon-btn {
        width: 32px;
        height: 32px;
        margin-right: -6px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .icon-btn.danger:hover {
        background: var(--bg-hover);
        color: var(--color-danger-text);
    }

    .folder-form {
        gap: 8px;
    }

    .text-input {
        flex: 1;
        min-width: 0;
        height: 34px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-input);
        font-size: 13.5px;
        outline: none;
    }

    .text-input:focus {
        border-color: var(--accent-text);
    }

    .text-btn {
        height: 34px;
        padding: 0 8px;
        font-size: 15px;
        color: var(--accent-text);
        flex-shrink: 0;
    }

    .text-btn:disabled {
        color: var(--text-muted);
    }

    @media (max-width: 768px) {
        .settings-view {
            padding: 12px 16px 36px;
            background: var(--bg-primary);
        }

        .settings-inner {
            gap: 28px;
        }

        .settings-head {
            gap: 8px;
        }

        h1 {
            font-size: 28px;
            font-weight: 700;
            letter-spacing: -0.025em;
        }

        .back-btn {
            display: grid;
            place-items: center;
            width: 44px;
            height: 44px;
            margin-left: -8px;
            border-radius: 50%;
            color: var(--text-primary);
        }

        /* Style A: Flat Hairlines — pure AMOLED black, no gray card slabs */
        .group-title {
            font-size: 11.5px;
            font-weight: 600;
            text-transform: uppercase;
            letter-spacing: 0.12em;
            color: color-mix(in srgb, var(--accent-text) 24%, var(--text-muted));
            padding: 0 0 8px;
            border-bottom: 1px solid var(--border-strong);
        }

        .group-surface {
            background: transparent;
            border: none;
            border-radius: 0;
        }

        .row {
            min-height: 56px;
            padding: 12px 0;
            border-bottom: 1px solid var(--border-subtle);
        }

        .row:has(.segmented) {
            flex-direction: column;
            align-items: stretch;
            gap: 10px;
        }

        .segmented {
            display: grid;
            grid-template-columns: repeat(3, minmax(0, 1fr));
            gap: 8px;
            background: transparent;
            padding: 0;
        }

        .segmented button {
            min-height: 44px;
            border-radius: 999px;
            border: 1px solid var(--border-strong);
            background: transparent;
        }

        .segmented button.on {
            background: var(--accent-color);
            border-color: var(--accent-color);
            color: var(--color-on-accent);
        }

        .row :global(.st-select),
        .icon-btn,
        .text-input,
        .text-btn {
            min-height: 44px;
        }

        .icon-btn {
            width: 44px;
        }

        .row :global(.st-slider) {
            height: 44px;
        }

        .row :global(.st-thumb) {
            width: 24px;
            height: 24px;
        }

        .dot {
            width: 44px;
            height: 44px;
        }

        .dot span {
            width: 26px;
            height: 26px;
        }

        .row:has(.dots) {
            flex-wrap: wrap;
        }

        .dots {
            justify-content: flex-start;
            margin-left: -7px;
        }
    }
</style>
