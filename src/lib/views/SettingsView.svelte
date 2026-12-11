<script lang="ts">
    import { Select, Slider, Switch } from 'bits-ui';
    import { onDestroy, onMount } from 'svelte';
    import { ArrowLeft, Check, ChevronDown, ChevronRight, Copy, Download, ExternalLink, FolderPlus, QrCode, RefreshCw, Search, Trash2, Wifi, X } from 'lucide-svelte';
    import { isTauriRuntime, listOutputDevicesCmd, openExternalUrl, pickFolder } from '../api';
    import { THEME_PRESETS } from '../color';
    import FolderPickerModal from '../components/FolderPickerModal.svelte';
    import { isAndroidUA } from '../mobile';
    import { sanitizeQrSvg } from '../qr';
    import { appStore } from '../stores/app.svelte';
    import type {
        BloomIntensity,
        CoverStyle,
        DiscoveredSyncServer,
        NowPlayingBackdropMode,
        ReplayGainMode,
        SyncProfile,
        SyncProgress,
        SyncStage,
    } from '../types';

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
    let syncPairingUrl = $state('');
    let syncToken = $state('');
    let scanningQr = $state(false);
    let copiedField = $state<'url' | 'token' | null>(null);
    let copyTimer: ReturnType<typeof setTimeout> | null = null;

    // Android back closes the folder picker modal (rendered at every width) first.
    const viewBack = (): boolean => {
        if (!pickerOpen) return false;
        pickerOpen = false;
        return true;
    };
    appStore.registerViewBack(viewBack);
    onDestroy(() => {
        appStore.clearViewBack(viewBack);
        if (copyTimer) {
            clearTimeout(copyTimer);
            copyTimer = null;
        }
    });
    onMount(() => {
        void (async () => {
            const saved = await appStore.loadSyncPairing();
            if (saved) {
                syncPairingUrl = saved.url;
                syncToken = saved.token;
            }
        })();
    });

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

    const bloomItems: { value: BloomIntensity; label: string }[] = [
        { value: 'off', label: 'Apagado' },
        { value: 'subtle', label: 'Sutil' },
        { value: 'intense', label: 'Intenso' },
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

    const discordStatusItems: { value: string; label: string }[] = [
        { value: 'details', label: 'Pista' },
        { value: 'state', label: 'Artista' },
        { value: 'name', label: 'Ciacco' },
    ];

    let discordStatusLabel = $derived(
        discordStatusItems.find((item) => item.value === appStore.settings.discordStatusDisplay)
            ?.label ?? 'Pista',
    );

    const syncProfileItems: { value: SyncProfile; label: string }[] = [
        { value: 'original', label: 'Original (sin pérdida)' },
        { value: 'compact192', label: 'Compacto Opus 192 kbps' },
        { value: 'compact256', label: 'Compacto Opus 256 kbps' },
    ];

    const syncStages: { id: SyncStage; label: string }[] = [
        { id: 'connecting', label: 'Conectando' },
        { id: 'comparing', label: 'Comparando' },
        { id: 'copying', label: 'Copiando' },
        { id: 'applying', label: 'Aplicando' },
    ];

    let outputDevices = $state<string[]>([]);
    $effect(() => {
        if (!isTauriRuntime() || isAndroidUA) return;
        void listOutputDevicesCmd()
            .then((devices) => (outputDevices = devices))
            .catch(() => {});
    });

    // Keep the saved pick in the list even while it is unplugged, so the selection
    // stays visible and the engine can re-open it when it shows up again.
    let outputDeviceItems = $derived(
        Array.from(
            new Set([
                ...(appStore.settings.outputDevice ? [appStore.settings.outputDevice] : []),
                ...outputDevices,
            ]),
        ).map((name) => ({ value: name, label: name })),
    );
    let outputDeviceLabel = $derived(
        appStore.settings.outputDevice
            ? appStore.settings.outputDevice
            : 'Predeterminado del sistema',
    );

    let syncProfileLabel = $derived(
        syncProfileItems.find((i) => i.value === appStore.syncServer.profile)?.label ??
            'Original (sin pérdida)',
    );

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

    let activeThemeIndex = $derived(
        Math.max(0, themeItems.findIndex((i) => i.value === appStore.settings.theme)),
    );
    let activeBloomIndex = $derived(
        Math.max(
            0,
            bloomItems.findIndex((i) => i.value === (appStore.settings.bloomIntensity ?? 'intense')),
        ),
    );
    let activePresetIndex = $derived(
        Math.max(0, THEME_PRESETS.findIndex((p) => p.id === appStore.themePresetId)),
    );
    let activeSwatchIndex = $derived(
        Math.max(
            0,
            accentSwatches.findIndex(
                (hex) => appStore.settings.fallbackAccentColor.toLowerCase() === hex,
            ),
        ),
    );

    function handleRadioKeydown(
        e: KeyboardEvent,
        count: number,
        currentIndex: number,
        selectAt: (index: number) => void,
    ) {
        let nextIndex = -1;
        if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
            nextIndex = (currentIndex + 1) % count;
        } else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
            nextIndex = (currentIndex - 1 + count) % count;
        } else if (e.key === 'Home') {
            nextIndex = 0;
        } else if (e.key === 'End') {
            nextIndex = count - 1;
        }
        if (nextIndex < 0) return;
        e.preventDefault();
        selectAt(nextIndex);
        const group = (e.currentTarget as HTMLElement).closest('[role="radiogroup"]');
        const radios = group?.querySelectorAll<HTMLElement>('[role="radio"]');
        radios?.[nextIndex]?.focus();
    }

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

    function formatBytes(bytes: number): string {
        if (!Number.isFinite(bytes) || bytes <= 0) return '0 MB';
        const mb = bytes / (1024 * 1024);
        return mb >= 10 ? `${mb.toFixed(1)} MB` : `${mb.toFixed(2)} MB`;
    }

    function formatSpeed(bytesPerSec: number): string {
        if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) return '0.0 MB/s';
        const mb = bytesPerSec / (1024 * 1024);
        if (mb >= 0.1) return `${mb.toFixed(1)} MB/s`;
        return `${Math.round(bytesPerSec / 1024)} KB/s`;
    }

    function syncStageRank(stage: SyncStage): number {
        switch (stage) {
            case 'connecting':
                return 0;
            case 'comparing':
                return 1;
            case 'copying':
                return 2;
            case 'applying':
                return 3;
            case 'done':
                return 4;
            default:
                return -1;
        }
    }

    function syncStageStatusText(progress: SyncProgress): string {
        switch (progress.stage) {
            case 'connecting':
                return 'Conectando con la PC…';
            case 'comparing':
                return 'Comparando biblioteca y listas…';
            case 'copying':
                return `Copiando ${progress.completedFiles}/${progress.totalFiles} archivos · ${formatSpeed(progress.bytesPerSec)}`;
            case 'applying':
                return 'Aplicando playlists y estadísticas…';
            case 'done':
                return 'Sincronización completada';
            case 'cancelled':
                return 'Sincronización cancelada';
            case 'error':
                return 'Error en la sincronización';
            default:
                return '';
        }
    }

    async function copySyncValue(field: 'url' | 'token', value: string | null) {
        if (!value) return;
        try {
            await navigator.clipboard?.writeText(value);
            copiedField = field;
            if (copyTimer) clearTimeout(copyTimer);
            copyTimer = setTimeout(() => {
                copiedField = null;
                copyTimer = null;
            }, 1800);
            appStore.showToast(field === 'url' ? 'URL copiada' : 'Token copiado');
        } catch {
            appStore.showToast('No se pudo copiar al portapapeles');
        }
    }

    async function handleScanQr() {
        if (!isTauriRuntime() || scanningQr) return;
        scanningQr = true;
        try {
            const { scan, Format } = await import('@tauri-apps/plugin-barcode-scanner');
            const scanned = await scan({ formats: [Format.QRCode] });
            const content = scanned?.content?.trim();
            if (!content) return;
            syncPairingUrl = content;
            // The QR carries the token; a stale saved token must not win over it.
            if (content.includes('token=')) syncToken = '';
            await appStore.startLanSyncClient(content, syncToken || null);
        } catch (err) {
            const msg = err instanceof Error ? err.message : String(err);
            // Closing the camera rejects the scan: that is not an error.
            if (!/cancel/i.test(msg)) {
                appStore.showToast('No se pudo abrir la cámara para leer el QR');
            }
        } finally {
            scanningQr = false;
        }
    }

    // Hide this PC's own advertisement when it is the running server.
    let discoveredOthers = $derived(
        appStore.discoveredSyncServers.filter(
            (s) => !(appStore.syncServer.running && s.url.endsWith(`:${appStore.syncServer.port}`)),
        ),
    );

    async function pairWithDiscovered(server: DiscoveredSyncServer) {
        syncPairingUrl = server.url;
        syncToken = server.token;
        await appStore.startLanSyncClient(server.url, server.token);
    }

    async function handleStartSyncClient(e: Event) {
        e.preventDefault();
        if (!syncPairingUrl.trim()) return;
        await appStore.startLanSyncClient(syncPairingUrl, syncToken || null);
    }

    async function handleForgetSyncPairing() {
        await appStore.forgetSyncPairing();
        syncPairingUrl = '';
        syncToken = '';
        appStore.showToast('Emparejamiento olvidado');
    }
</script>

{#snippet toggle(checked: boolean, label: string, onChange: (v: boolean) => void, disabled = false)}
    <Switch.Root class="st-switch" {checked} {disabled} aria-label={label} onCheckedChange={onChange}>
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
            <Select.Content class="ciacco-menu-content" sideOffset={4} align="end">
                {#each items as item (item.value)}
                    <Select.Item value={item.value} label={item.label} class="ciacco-menu-item">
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
                        {#each themeItems as item, i (item.value)}
                            {@const on = appStore.settings.theme === item.value}
                            <button
                                role="radio"
                                aria-checked={on}
                                tabindex={i === activeThemeIndex ? 0 : -1}
                                class:on
                                onclick={() => void appStore.updateSettings({ theme: item.value })}
                                onkeydown={(e) =>
                                    handleRadioKeydown(e, themeItems.length, i, (idx) => {
                                        void appStore.updateSettings({ theme: themeItems[idx].value });
                                    })}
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
                        {#each THEME_PRESETS as preset, i (preset.id)}
                            {@const on = appStore.themePresetId === preset.id}
                            <button
                                class="dot"
                                class:on
                                role="radio"
                                aria-checked={on}
                                tabindex={i === activePresetIndex ? 0 : -1}
                                aria-label={preset.name}
                                title={preset.name}
                                onclick={() => appStore.setThemePreset(preset.id)}
                                onkeydown={(e) =>
                                    handleRadioKeydown(e, THEME_PRESETS.length, i, (idx) => {
                                        appStore.setThemePreset(THEME_PRESETS[idx].id);
                                    })}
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
                    <div class="row-text">
                        <span class="row-label">Color de respaldo</span>
                        <span class="row-hint">
                            Se usa al seguir la carátula si esta no da un color
                        </span>
                    </div>
                    <div class="dots" role="radiogroup" aria-label="Color de respaldo">
                        {#each accentSwatches as hex, i (hex)}
                            {@const on = appStore.settings.fallbackAccentColor.toLowerCase() === hex}
                            <button
                                class="dot"
                                class:on
                                role="radio"
                                aria-checked={on}
                                tabindex={i === activeSwatchIndex ? 0 : -1}
                                aria-label={`Color ${hex}`}
                                onclick={() =>
                                    void appStore.updateSettings({ fallbackAccentColor: hex })}
                                onkeydown={(e) =>
                                    handleRadioKeydown(e, accentSwatches.length, i, (idx) => {
                                        void appStore.updateSettings({
                                            fallbackAccentColor: accentSwatches[idx],
                                        });
                                    })}
                            >
                                <span style="background:{hex}"></span>
                            </button>
                        {/each}
                    </div>
                </div>

                <div class="row">
                    <div class="row-text">
                        <span class="row-label">Brillo ambiental</span>
                        <span class="row-hint">Resplandor reactivo de la portada</span>
                    </div>
                    <div class="segmented" role="radiogroup" aria-label="Brillo ambiental">
                        {#each bloomItems as item, i (item.value)}
                            {@const on = (appStore.settings.bloomIntensity ?? 'intense') === item.value}
                            <button
                                role="radio"
                                aria-checked={on}
                                tabindex={i === activeBloomIndex ? 0 : -1}
                                class:on
                                onclick={() => void appStore.updateSettings({ bloomIntensity: item.value })}
                                onkeydown={(e) =>
                                    handleRadioKeydown(e, bloomItems.length, i, (idx) => {
                                        void appStore.updateSettings({ bloomIntensity: bloomItems[idx].value });
                                    })}
                            >
                                {item.label}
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
                {#if isTauriRuntime() && !isAndroidUA}
                    <div class="row">
                        <div class="row-text">
                            <span class="row-label">Salida de audio</span>
                            <span class="row-hint">Auriculares, altavoces o Bluetooth</span>
                        </div>
                        {@render picker(
                            appStore.settings.outputDevice ?? '',
                            [{ value: '', label: 'Predeterminado del sistema' }, ...outputDeviceItems],
                            outputDeviceLabel,
                            'Salida de audio',
                            (v) => void appStore.updateSettings({ outputDevice: v || null }),
                        )}
                    </div>
                {/if}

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
                    {#if appStore.settings.enableDiscordRichPresence}
                        <div class="row">
                            <div class="row-text">
                                <span class="row-label">Carátula del álbum</span>
                                <span class="row-hint">Se busca en Deezer y, si falla, en iTunes</span>
                            </div>
                            {@render toggle(
                                appStore.settings.discordShowCover,
                                'Carátula del álbum en Discord',
                                (v) => void appStore.updateSettings({ discordShowCover: v }),
                            )}
                        </div>
                        <div class="row">
                            <div class="row-text">
                                <span class="row-label">Detalles técnicos</span>
                                <span class="row-hint">Formato y calidad (FLAC · 44 kHz, MP3 · 320 kbps)</span>
                            </div>
                            {@render toggle(
                                appStore.settings.discordShowTechnical,
                                'Detalles técnicos en Discord',
                                (v) => void appStore.updateSettings({ discordShowTechnical: v }),
                            )}
                        </div>
                        <div class="row">
                            <div class="row-text">
                                <span class="row-label">Botones</span>
                                <span class="row-hint">Buscar en YouTube y abrir el repositorio</span>
                            </div>
                            {@render toggle(
                                appStore.settings.discordShowButtons,
                                'Botones en Discord',
                                (v) => void appStore.updateSettings({ discordShowButtons: v }),
                            )}
                        </div>
                        <div class="row">
                            <div class="row-text">
                                <span class="row-label">Nombre en Discord</span>
                                <span class="row-hint">Lo que muestra tu perfil al escuchar</span>
                            </div>
                            {@render picker(
                                appStore.settings.discordStatusDisplay,
                                discordStatusItems,
                                discordStatusLabel,
                                'Nombre en Discord',
                                (v) =>
                                    void appStore.updateSettings({
                                        discordStatusDisplay: v as
                                            | 'details'
                                            | 'state'
                                            | 'name',
                                    }),
                            )}
                        </div>
                        <div class="row">
                            <div class="row-text">
                                <span class="row-label">Mostrar al estar inactivo</span>
                                <span class="row-hint">«Explorando la biblioteca» con la app abierta</span>
                            </div>
                            {@render toggle(
                                appStore.settings.discordIdlePresence,
                                'Presencia inactiva en Discord',
                                (v) => void appStore.updateSettings({ discordIdlePresence: v }),
                            )}
                        </div>
                    {/if}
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
                        <span class="row-label">Karaoke heurístico</span>
                        <span class="row-hint">
                            Reparte las palabras por la línea si la letra no trae tiempos por
                            palabra; desactivado, solo se resalta la línea.
                        </span>
                    </div>
                    {@render toggle(
                        appStore.settings.karaokeHeuristic,
                        'Karaoke heurístico',
                        (v) => void appStore.updateSettings({ karaokeHeuristic: v }),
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

        <section class="group" aria-labelledby="g-sync">
            <h2 id="g-sync" class="group-title">Sincronización LAN</h2>
            <div class="group-surface">
                {#if !isAndroidUA}
                    <div class="row">
                        <div class="row-text">
                            <span class="row-label">Servidor PC (opt-in)</span>
                            <span class="row-hint">
                                Comparte música, listas .m3u8 y estadísticas por Wi-Fi local
                            </span>
                        </div>
                        {@render toggle(
                            appStore.syncServer.running,
                            'Servidor de sincronización LAN',
                            () => void appStore.toggleLanSyncServer(appStore.syncServer.profile),
                            appStore.syncServerBusy,
                        )}
                    </div>

                    <div class="row">
                        <div class="row-text">
                            <span class="row-label">Perfil de envío</span>
                            <span class="row-hint">Compacto transcodifica a Opus (requiere ffmpeg)</span>
                        </div>
                        {@render picker(
                            appStore.syncServer.profile,
                            syncProfileItems,
                            syncProfileLabel,
                            'Perfil de envío LAN',
                            (v) => void appStore.setLanSyncProfile(v as SyncProfile),
                        )}
                    </div>

                    {#if appStore.syncServerError}
                        <div class="row">
                            <p class="update-error" role="alert">{appStore.syncServerError}</p>
                        </div>
                    {/if}

                    {#if appStore.syncServer.running}
                        {@const safeQrSvg = sanitizeQrSvg(appStore.syncServer.qrSvg)}
                        <div class="row row-stack sync-card">
                            <div class="row-line">
                                <span class="sync-status-pill">Servidor activo</span>
                                <span class="row-hint tabular-num">
                                    {appStore.syncServer.trackCount} canciones disponibles
                                </span>
                            </div>

                            {#if safeQrSvg}
                                <div class="sync-qr-wrap">
                                    <div
                                        class="sync-qr-box"
                                        role="img"
                                        aria-label="Código QR de emparejamiento LAN"
                                    >
                                        {@html safeQrSvg}
                                    </div>
                                </div>
                            {/if}

                            {#if appStore.syncServer.url}
                                <div class="sync-copy-block">
                                    <span class="sync-label">URL de emparejamiento</span>
                                    <div class="sync-copy-row">
                                        <code class="sync-code truncate" title={appStore.syncServer.url}>
                                            {appStore.syncServer.url}
                                        </code>
                                        <button
                                            type="button"
                                            class="sync-copy-btn"
                                            aria-label="Copiar URL de emparejamiento"
                                            onclick={() => void copySyncValue('url', appStore.syncServer.url)}
                                        >
                                            {#if copiedField === 'url'}
                                                <Check size={15} />
                                            {:else}
                                                <Copy size={15} />
                                            {/if}
                                        </button>
                                    </div>
                                </div>
                            {/if}

                            {#if appStore.syncServer.token}
                                <div class="sync-copy-block">
                                    <span class="sync-label">Token de acceso</span>
                                    <div class="sync-copy-row">
                                        <code class="sync-code truncate" title={appStore.syncServer.token}>
                                            {appStore.syncServer.token}
                                        </code>
                                        <button
                                            type="button"
                                            class="sync-copy-btn"
                                            aria-label="Copiar token de acceso"
                                            onclick={() => void copySyncValue('token', appStore.syncServer.token)}
                                        >
                                            {#if copiedField === 'token'}
                                                <Check size={15} />
                                            {:else}
                                                <Copy size={15} />
                                            {/if}
                                        </button>
                                    </div>
                                </div>
                            {/if}
                        </div>
                    {/if}
                {/if}

                <div class="row row-stack sync-card">
                    <div class="row-text">
                        <span class="row-label">Cliente Móvil / Espejo</span>
                        <span class="row-hint">
                            Recibe tu librería, listas .m3u8 y estadísticas desde una PC
                        </span>
                    </div>

                    {#if isAndroidUA && isTauriRuntime()}
                        <button
                            type="button"
                            class="sync-scan-btn"
                            disabled={appStore.syncBusy || scanningQr}
                            onclick={() => void handleScanQr()}
                        >
                            <QrCode size={16} />
                            <span>{scanningQr ? 'Abriendo cámara…' : 'Escanear QR del PC'}</span>
                        </button>
                    {/if}

                    {#if isTauriRuntime()}
                        <div class="sync-discover">
                            <button
                                type="button"
                                class="sync-discover-btn"
                                disabled={appStore.syncBusy || appStore.discoveringSyncServers}
                                onclick={() => void appStore.discoverLanSyncServers()}
                            >
                                <Search size={15} />
                                <span>
                                    {appStore.discoveringSyncServers
                                        ? 'Buscando PCs en la red…'
                                        : 'Buscar PCs en la red'}
                                </span>
                            </button>

                            {#if discoveredOthers.length > 0}
                                <ul class="sync-discovered-list" aria-label="PCs encontradas">
                                    {#each discoveredOthers as server (server.url)}
                                        <li>
                                            <button
                                                type="button"
                                                class="sync-discovered-item"
                                                disabled={appStore.syncBusy}
                                                onclick={() => void pairWithDiscovered(server)}
                                            >
                                                <Wifi size={15} />
                                                <span class="sync-discovered-name truncate">{server.name}</span>
                                                <span class="sync-discovered-url tabular-num">
                                                    {server.url.replace('http://', '')}
                                                </span>
                                            </button>
                                        </li>
                                    {/each}
                                </ul>
                            {/if}
                        </div>
                    {/if}

                    {#if appStore.savedSyncPairing}
                        <div class="sync-copy-block">
                            <span class="sync-label">Último emparejamiento</span>
                            <div class="sync-copy-row">
                                <code class="sync-code truncate" title={appStore.savedSyncPairing.url}>
                                    {appStore.savedSyncPairing.url}
                                </code>
                                <button
                                    type="button"
                                    class="sync-copy-btn"
                                    onclick={() => void handleForgetSyncPairing()}
                                >
                                    Olvidar
                                </button>
                            </div>
                        </div>
                    {/if}

                    <form class="sync-form" onsubmit={handleStartSyncClient}>
                        <div class="sync-field">
                            <label class="sync-label" for="sync-pairing-url">
                                URL de emparejamiento o código QR
                            </label>
                            <input
                                id="sync-pairing-url"
                                type="text"
                                class="text-input sync-input"
                                placeholder="ciacco-sync://192.168.1.10:12345?v=4&token=..."
                                autocomplete="off"
                                autocapitalize="off"
                                spellcheck={false}
                                disabled={appStore.syncBusy}
                                bind:value={syncPairingUrl}
                            />
                        </div>

                        <div class="sync-field">
                            <label class="sync-label" for="sync-token">
                                Token (opcional si ya viene en la URL)
                            </label>
                            <input
                                id="sync-token"
                                type="text"
                                class="text-input sync-input"
                                placeholder="Token de sesión"
                                autocomplete="off"
                                autocapitalize="off"
                                spellcheck={false}
                                disabled={appStore.syncBusy}
                                bind:value={syncToken}
                            />
                        </div>

                        <div class="sync-actions">
                            <button
                                type="submit"
                                class="update-btn sync-submit-btn"
                                disabled={appStore.syncBusy || !syncPairingUrl.trim()}
                            >
                                <Wifi size={15} />
                                <span>{appStore.syncBusy ? 'Sincronizando…' : 'Sincronizar ahora'}</span>
                            </button>

                            {#if appStore.syncBusy}
                                <button
                                    type="button"
                                    class="sync-cancel-btn"
                                    onclick={() => void appStore.cancelLanSyncClient()}
                                >
                                    <X size={15} />
                                    <span>Cancelar</span>
                                </button>
                            {/if}
                        </div>
                    </form>

                    {#if appStore.syncBusy || appStore.syncProgress.stage !== 'idle'}
                        {@const prog = appStore.syncProgress}
                        {@const rank = syncStageRank(prog.stage)}
                        {@const pct =
                            prog.stage === 'copying' && prog.totalFiles > 0
                                ? Math.max(
                                      0,
                                      Math.min(
                                          100,
                                          Math.round((prog.completedFiles / prog.totalFiles) * 100),
                                      ),
                                  )
                                : prog.stage === 'done'
                                  ? 100
                                  : null}
                        <div class="sync-progress-card">
                            <ol class="sync-stages" aria-label="Etapas de sincronización">
                                {#each syncStages as step, idx (step.id)}
                                    {@const isDone = rank > idx}
                                    {@const isActive = prog.stage === step.id}
                                    <li class="sync-stage" class:done={isDone} class:active={isActive}>
                                        <span>{step.label}</span>
                                    </li>
                                {/each}
                            </ol>

                            {#if prog.running || prog.stage === 'done'}
                                <div
                                    class="update-progress-track"
                                    role="progressbar"
                                    aria-label="Progreso de sincronización LAN"
                                    aria-valuemin={0}
                                    aria-valuemax={100}
                                    aria-valuenow={pct ?? undefined}
                                >
                                    <div
                                        class="update-progress-fill"
                                        class:indeterminate={pct === null}
                                        style:transform={pct !== null ? `scaleX(${pct / 100})` : undefined}
                                    ></div>
                                </div>
                            {/if}

                            <p class="sync-status-line tabular-num" aria-live="polite">
                                {syncStageStatusText(prog)}
                            </p>

                            {#if prog.currentFile && prog.stage === 'copying'}
                                <p class="row-hint truncate" title={prog.currentFile}>
                                    {prog.currentFile}
                                </p>
                            {/if}

                            {#if prog.error || appStore.syncError}
                                <p class="update-error" role="alert">
                                    {prog.error ?? appStore.syncError}
                                </p>
                            {/if}
                        </div>
                    {:else if appStore.syncError}
                        <p class="update-error" role="alert">{appStore.syncError}</p>
                    {/if}

                    {#if appStore.syncResult && !appStore.syncBusy}
                        {@const res = appStore.syncResult}
                        <div class="sync-summary tabular-num" aria-live="polite">
                            <span>{res.copied} copiados</span>
                            <span>{res.skipped} omitidos</span>
                            <span>{res.deleted} eliminados</span>
                            <span>{res.playlistsApplied} listas</span>
                            <span>{res.statsApplied} estadísticas</span>
                        </div>
                    {/if}
                </div>
            </div>
        </section>

        <section class="group" aria-labelledby="g-recorrido">
            <h2 id="g-recorrido" class="group-title">Recorrido de inicio</h2>
            <div class="group-surface">
                <button
                    type="button"
                    class="row row-link"
                    onclick={() => void appStore.updateSettings({ onboardingVersion: 0 })}
                >
                    <div class="row-text">
                        <span class="row-label">Volver a ver el recorrido</span>
                        <span class="row-hint">Tema, biblioteca, audio y letras en 5 pasos</span>
                    </div>
                    <ChevronRight size={16} />
                </button>
            </div>
        </section>

        <section class="group" aria-labelledby="g-actualizaciones">
            <h2 id="g-actualizaciones" class="group-title">Actualizaciones</h2>
            <div class="group-surface">
                <div class="row">
                    <div class="row-text">
                        <span class="row-label">Buscar actualizaciones al iniciar</span>
                        <span class="row-hint">Comprueba nuevas versiones en segundo plano</span>
                    </div>
                    {@render toggle(
                        appStore.settings.autoCheckUpdates !== false,
                        'Buscar actualizaciones al iniciar',
                        (v) => void appStore.updateSettings({ autoCheckUpdates: v }),
                    )}
                </div>

                <button
                    type="button"
                    class="row row-link"
                    disabled={appStore.checkingUpdates || appStore.installingUpdate}
                    onclick={() => void appStore.checkForUpdates(false)}
                >
                    <div class="row-text">
                        <span class="row-label">Buscar actualizaciones</span>
                        {#if appStore.checkingUpdates}
                            <span class="row-hint" aria-live="polite">Buscando nueva versión…</span>
                        {:else if appStore.updateInfo}
                            <span class="row-hint tabular-num">
                                {appStore.updateInfo.available
                                    ? `Versión actual v${appStore.updateInfo.currentVersion}`
                                    : `Al día · v${appStore.updateInfo.currentVersion}`}
                            </span>
                        {/if}
                    </div>
                    <span class="row-value" aria-live="polite">
                        {#if appStore.checkingUpdates}
                            Buscando…
                        {/if}
                        <RefreshCw size={15} class={appStore.checkingUpdates ? 'update-spin' : ''} />
                    </span>
                </button>

                {#if appStore.updateInfo?.available}
                    {@const info = appStore.updateInfo}
                    {@const progress = appStore.updateProgress}
                    {@const rawPct =
                        progress?.percent ??
                        (progress?.total && progress.total > 0
                            ? (progress.downloaded / progress.total) * 100
                            : null)}
                    {@const pct =
                        rawPct !== null && Number.isFinite(rawPct)
                            ? Math.max(0, Math.min(100, Math.round(rawPct)))
                            : null}
                    <div class="row row-stack update-card">
                        <div class="row-line">
                            <div class="update-title">
                                <span class="row-label">Nueva versión disponible</span>
                                <span class="version-badge tabular-num">v{info.latestVersion}</span>
                            </div>
                            {#if info.assetSize}
                                <span class="row-hint tabular-num">{formatBytes(info.assetSize)}</span>
                            {/if}
                        </div>

                        {#if info.releaseNotes.trim()}
                            <div class="release-notes" role="region" aria-label="Notas de la versión">
                                {info.releaseNotes.trim()}
                            </div>
                        {/if}

                        {#if appStore.installingUpdate}
                            <div class="update-progress-wrap">
                                <div
                                    class="update-progress-track"
                                    role="progressbar"
                                    aria-label="Progreso de descarga"
                                    aria-valuemin={0}
                                    aria-valuemax={100}
                                    aria-valuenow={pct ?? undefined}
                                >
                                    <div
                                        class="update-progress-fill"
                                        class:indeterminate={pct === null}
                                        style:transform={pct !== null ? `scaleX(${pct / 100})` : undefined}
                                    ></div>
                                </div>
                                <span class="row-hint tabular-num" aria-live="polite">
                                    {#if progress?.total}
                                        {pct ?? 0}% · {formatBytes(progress.downloaded)} / {formatBytes(progress.total)}
                                    {:else if progress && progress.downloaded > 0}
                                        Descargando… {formatBytes(progress.downloaded)}
                                    {:else}
                                        Preparando descarga…
                                    {/if}
                                </span>
                            </div>
                        {/if}

                        {#if appStore.updateError}
                            <p class="update-error" role="alert">{appStore.updateError}</p>
                        {/if}

                        <div class="update-actions">
                            <button
                                type="button"
                                class="update-btn"
                                disabled={appStore.installingUpdate}
                                onclick={() => void appStore.installUpdate()}
                            >
                                {#if appStore.installingUpdate}
                                    Instalando…
                                {:else if info.canAutoInstall}
                                    <Download size={15} />
                                    <span>Descargar e instalar</span>
                                {:else}
                                    <ExternalLink size={15} />
                                    <span>Abrir release</span>
                                {/if}
                            </button>
                            {#if appStore.updateError && info.canAutoInstall}
                                <button
                                    type="button"
                                    class="update-link-btn"
                                    onclick={() => void openExternalUrl(info.releaseUrl)}
                                >
                                    Abrir release
                                </button>
                            {/if}
                        </div>
                    </div>
                {:else if appStore.updateError}
                    <div class="row">
                        <p class="update-error" role="alert">{appStore.updateError}</p>
                    </div>
                {/if}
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

    .row-link:focus-visible {
        outline-offset: -2px;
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
        box-shadow: inset 0 0 0 1px var(--border-strong);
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
    }

    .text-input:focus {
        border-color: var(--accent-text);
    }

    .text-input:focus-visible {
        outline: 2px solid var(--accent-color);
        outline-offset: 2px;
    }

    /* LAN Sync */
    .sync-card {
        gap: 12px;
        padding-top: 12px;
        padding-bottom: 14px;
    }

    .sync-status-pill {
        display: inline-flex;
        align-items: center;
        padding: 2px 9px;
        border-radius: 999px;
        background: var(--accent-soft);
        color: var(--accent-text);
        font-size: 12px;
        font-weight: 600;
    }

    .sync-qr-wrap {
        display: flex;
        justify-content: center;
        padding: 4px 0;
    }

    .sync-qr-box {
        background: #ffffff;
        padding: 10px;
        border-radius: var(--radius-md);
        border: 1px solid var(--border-subtle);
        width: fit-content;
        max-width: 100%;
    }

    .sync-qr-box :global(svg) {
        display: block;
        width: 176px;
        max-width: 100%;
        height: auto;
    }

    .sync-copy-block,
    .sync-field {
        display: flex;
        flex-direction: column;
        gap: 5px;
        min-width: 0;
    }

    .sync-label {
        font-size: 12px;
        color: var(--text-muted);
    }

    .sync-copy-row {
        display: flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
    }

    .sync-code {
        flex: 1;
        min-width: 0;
        padding: 7px 10px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-input);
        font-family: var(--font-mono);
        font-size: 12px;
        color: var(--text-secondary);
        user-select: text;
        -webkit-user-select: text;
    }

    .sync-copy-btn {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        min-width: 36px;
        min-height: 36px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-strong);
        color: var(--text-secondary);
        flex-shrink: 0;
    }

    .sync-copy-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .sync-form {
        display: flex;
        flex-direction: column;
        gap: 10px;
    }

    .sync-input {
        width: 100%;
        flex: initial;
    }

    .sync-actions {
        display: flex;
        align-items: center;
        gap: 10px;
        flex-wrap: wrap;
        padding-top: 2px;
    }

    .sync-cancel-btn {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 6px;
        min-height: 36px;
        padding: 0 14px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--color-danger-border);
        background: var(--color-danger-soft);
        color: var(--color-danger-text);
        font-size: 13.5px;
        font-weight: 500;
    }

    .sync-cancel-btn:hover {
        background: var(--color-danger-hover);
    }

    .sync-scan-btn {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 8px;
        min-height: 40px;
        padding: 0 16px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 13.5px;
        font-weight: 500;
    }

    .sync-scan-btn:hover:not(:disabled) {
        background: var(--accent-color-hover);
    }

    .sync-scan-btn:disabled {
        opacity: 0.55;
        cursor: default;
    }

    .sync-discover {
        display: flex;
        flex-direction: column;
        gap: 8px;
    }

    .sync-discover-btn {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 8px;
        min-height: 40px;
        padding: 0 16px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-strong);
        background: var(--bg-input);
        color: var(--text-primary);
        font-size: 13.5px;
        font-weight: 500;
    }

    .sync-discover-btn:hover:not(:disabled) {
        border-color: var(--accent-color);
    }

    .sync-discover-btn:disabled {
        opacity: 0.55;
        cursor: default;
    }

    .sync-discovered-list {
        list-style: none;
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .sync-discovered-item {
        display: flex;
        align-items: center;
        gap: 8px;
        width: 100%;
        min-height: 38px;
        padding: 0 12px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-input);
        color: var(--text-primary);
        font-size: 13px;
        text-align: left;
    }

    .sync-discovered-item:hover:not(:disabled) {
        border-color: var(--accent-color);
    }

    .sync-discovered-name {
        flex: 1;
        min-width: 0;
        font-weight: 500;
    }

    .sync-discovered-url {
        color: var(--text-secondary);
        font-size: 12px;
    }

    .sync-progress-card {
        display: flex;
        flex-direction: column;
        gap: 8px;
        padding: 10px 12px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-input);
    }

    .sync-stages {
        list-style: none;
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
    }

    .sync-stage {
        font-size: 11.5px;
        padding: 2px 8px;
        border-radius: 999px;
        background: var(--bg-active);
        color: var(--text-muted);
    }

    .sync-stage.active {
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-weight: 600;
    }

    .sync-stage.done {
        background: var(--accent-soft);
        color: var(--accent-text);
    }

    .sync-status-line {
        font-size: 13px;
        color: var(--text-secondary);
    }

    .sync-summary {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
    }

    .sync-summary span {
        font-size: 12px;
        padding: 3px 9px;
        border-radius: 999px;
        background: var(--bg-input);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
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

    /* Updates */
    .row-value :global(.update-spin) {
        animation: update-spin 900ms linear infinite;
    }

    @keyframes update-spin {
        to {
            transform: rotate(360deg);
        }
    }

    .update-card {
        gap: 10px;
        padding-top: 12px;
        padding-bottom: 14px;
    }

    .update-title {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
        flex-wrap: wrap;
    }

    .version-badge {
        display: inline-flex;
        align-items: center;
        padding: 2px 8px;
        border-radius: 999px;
        background: var(--accent-soft);
        color: var(--accent-text);
        font-size: 12px;
        font-weight: 600;
        line-height: 1.4;
    }

    .release-notes {
        max-height: 120px;
        overflow-y: auto;
        padding: 10px 12px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-input);
        font-size: 12.5px;
        line-height: 1.5;
        color: var(--text-secondary);
        white-space: pre-wrap;
        word-break: break-word;
    }

    .update-progress-wrap {
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .update-progress-track {
        position: relative;
        height: 5px;
        border-radius: 999px;
        background: var(--bg-active);
        overflow: hidden;
    }

    .update-progress-fill {
        position: absolute;
        inset: 0;
        border-radius: 999px;
        background: var(--accent-color);
        transform-origin: left center;
        transition: transform 150ms var(--ease-out-quart);
    }

    .update-progress-fill.indeterminate {
        width: 40%;
        animation: update-indeterminate 1.2s ease-in-out infinite;
    }

    @keyframes update-indeterminate {
        0% {
            transform: translateX(-100%);
        }
        100% {
            transform: translateX(350%);
        }
    }

    .update-error {
        font-size: 12.5px;
        color: var(--color-danger-text);
    }

    .update-actions {
        display: flex;
        align-items: center;
        gap: 10px;
        flex-wrap: wrap;
    }

    .update-btn {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 7px;
        min-height: 36px;
        padding: 0 14px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 13.5px;
        font-weight: 500;
    }

    .update-btn:hover:not(:disabled) {
        background: var(--accent-color-hover);
    }

    .update-link-btn {
        display: inline-flex;
        align-items: center;
        min-height: 36px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        font-size: 13.5px;
        color: var(--accent-text);
    }

    .update-link-btn:hover {
        background: var(--bg-hover);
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
        .text-btn,
        .update-btn,
        .update-link-btn,
        .sync-copy-btn,
        .sync-cancel-btn {
            min-height: 44px;
        }

        .sync-copy-btn {
            min-width: 44px;
        }

        .update-btn,
        .sync-cancel-btn {
            padding: 0 18px;
            border-radius: 999px;
        }

        .icon-btn {
            width: 44px;
        }

        .row :global(.st-slider) {
            height: 44px;
        }

        .row :global(.st-switch) {
            position: relative;
        }

        /* Visual stays compact; the touch target reaches 44px on mobile. */
        .row :global(.st-switch::before) {
            content: '';
            position: absolute;
            inset: -9px 0;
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
