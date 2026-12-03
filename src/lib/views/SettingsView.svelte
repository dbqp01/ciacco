<script lang="ts">
    import { Select, Switch } from 'bits-ui';
    import {
        ArrowLeft,
        Check,
        ChevronDown,
        FolderOpen,
        FolderPlus,
        Keyboard,
        RefreshCw,
        Trash2,
    } from 'lucide-svelte';
    import { pickNativeFolder } from '../api';
    import { THEME_PRESETS } from '../color';
    import FolderPickerModal from '../components/FolderPickerModal.svelte';
    import { isMobile } from '../mobile';
    import { appStore } from '../stores/app.svelte';
    import type { CoverStyle, NowPlayingBackdropMode } from '../types';

    interface Props {
        onClose?: () => void;
    }

    let { onClose }: Props = $props();

    let newFolderPath = $state('');
    let pickerOpen = $state(false);
    let showManualPath = $state(false);

    const accentSwatches = [
        '#4883e0',
        '#6260e3',
        '#f0266f',
        '#f5004a',
        '#f78f1e',
        '#10b981',
        '#3fdcdd',
        '#88c0d0',
    ];

    const themeItems = [
        { value: 'dark', label: 'Dark' },
        { value: 'light', label: 'Light' },
        { value: 'system', label: 'System' },
    ];

    const replayGainItems = [
        { value: 'off', label: 'Off' },
        { value: 'track', label: 'Track' },
        { value: 'album', label: 'Album' },
    ];

    const backdropItems: { value: NowPlayingBackdropMode; label: string }[] = [
        { value: 'blurred', label: 'Blurred Cover' },
        { value: 'gradient', label: 'Ambient Gradient' },
        { value: 'solid', label: 'Minimal Solid' },
    ];

    const coverStyleItems: { value: CoverStyle; label: string }[] = [
        { value: 'rounded', label: 'Rounded' },
        { value: 'square', label: 'Square' },
    ];

    let themeLabel = $derived(
        themeItems.find((i) => i.value === appStore.settings.theme)?.label ?? 'Dark',
    );

    let replayGainLabel = $derived(
        replayGainItems.find((i) => i.value === appStore.settings.replayGainMode)?.label ?? 'Off',
    );

    let backdropLabel = $derived(
        backdropItems.find((i) => i.value === appStore.nowPlayingBackdrop)?.label ?? 'Blurred Cover',
    );

    let coverStyleLabel = $derived(
        coverStyleItems.find((i) => i.value === appStore.coverStyle)?.label ?? 'Rounded',
    );

    async function handleAddFolder(e: Event) {
        e.preventDefault();
        if (!newFolderPath.trim()) return;
        const p = newFolderPath.trim();
        newFolderPath = '';
        showManualPath = false;
        await appStore.addMusicFolder(p);
    }

    async function handleBrowseFolder() {
        if (!isMobile()) {
            const selected = await pickNativeFolder();
            if (selected !== undefined) {
                if (selected) {
                    await appStore.addMusicFolder(selected);
                }
                return;
            }
        }
        pickerOpen = true;
    }
</script>

<section class="settings-view">
    <div class="settings-inner">
        <div class="settings-head">
            {#if onClose}
                <button class="back-btn" onclick={onClose} title="Back to Collection">
                    <ArrowLeft size={15} />
                    <span>Back</span>
                </button>
            {/if}
            <h1>Settings</h1>
        </div>

        <div class="card">
            <div class="card-head">
                <div class="card-head-title">
                    <div class="card-title-row">
                        <h2>Music folders &amp; indexing</h2>
                        {#if appStore.statusMessage}
                            <span class="status-pill">{appStore.statusMessage}</span>
                        {/if}
                    </div>
                    <p>Manage directories scanned into your Dopamine library.</p>
                </div>
                <div class="folder-cta-row">
                    <button
                        type="button"
                        class="primary-btn accent-transition"
                        onclick={() => void handleBrowseFolder()}
                    >
                        <FolderOpen size={14} />
                        <span>Browse Folder</span>
                    </button>
                    <button
                        type="button"
                        class="secondary-btn"
                        disabled={appStore.isIndexing}
                        onclick={() => void appStore.reindexLibrary()}
                    >
                        <RefreshCw size={14} class={appStore.isIndexing ? 'spin' : ''} />
                        <span>{appStore.isIndexing ? 'Indexing…' : 'Re-index'}</span>
                    </button>
                    <button
                        type="button"
                        class="icon-btn manual-toggle-btn"
                        class:active={showManualPath}
                        title="Enter folder path manually"
                        aria-label="Enter folder path manually"
                        onclick={() => {
                            showManualPath = !showManualPath;
                        }}
                    >
                        <Keyboard size={14} />
                    </button>
                </div>
            </div>

            {#if showManualPath}
                <form class="folder-form" onsubmit={handleAddFolder}>
                    <input
                        type="text"
                        class="text-input"
                        placeholder="Add folder path (e.g. /storage/emulated/0/Syncthing/Music)"
                        bind:value={newFolderPath}
                    />
                    <button type="submit" class="secondary-btn" disabled={!newFolderPath.trim()}>
                        <FolderPlus size={14} />
                        <span>Add</span>
                    </button>
                </form>
            {/if}

            {#if appStore.folders.length > 0}
                <div class="folder-list">
                    {#each appStore.folders as folder (folder.id)}
                        <div class="folder-item">
                            <span class="truncate">{folder.path}</span>
                            <button
                                class="icon-btn danger"
                                aria-label="Remove folder"
                                onclick={() => void appStore.removeMusicFolder(folder.id)}
                            >
                                <Trash2 size={14} />
                            </button>
                        </div>
                    {/each}
                </div>
            {:else}
                <p class="muted-note">No music folders configured yet.</p>
            {/if}
        </div>

        <div class="card">
            <h2>Appearance</h2>

            <div class="preset-block">
                <div class="label">Theme preset</div>
                <div class="desc">Authentic Dopamine color palettes with calibrated surface depth.</div>
                <div class="preset-grid" role="radiogroup" aria-label="Theme preset">
                    {#each THEME_PRESETS as preset (preset.id)}
                        {@const isActive = appStore.themePresetId === preset.id}
                        <button
                            class="preset-chip"
                            class:active={isActive}
                            role="radio"
                            aria-checked={isActive}
                            onclick={() => appStore.setThemePreset(preset.id)}
                        >
                            <span
                                class="preset-orb"
                                style="background: linear-gradient(135deg, {preset.primaryColor}, {preset.secondaryColor})"
                            ></span>
                            <span class="preset-meta">
                                <span class="preset-name">{preset.name}</span>
                                <span class="preset-desc truncate">{preset.description}</span>
                            </span>
                        </button>
                    {/each}
                </div>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Color mode</div>
                    <div class="desc">Choose dark, light, or follow your OS theme.</div>
                </div>
                <Select.Root
                    type="single"
                    value={appStore.settings.theme}
                    items={themeItems}
                    onValueChange={(val) => {
                        void appStore.updateSettings({ theme: val as 'dark' | 'light' | 'system' });
                    }}
                >
                    <Select.Trigger class="dopamine-select-trigger" aria-label="Theme">
                        <span>{themeLabel}</span>
                        <ChevronDown size={13} />
                    </Select.Trigger>
                    <Select.Portal>
                        <Select.Content class="dopamine-menu-content" sideOffset={4} align="end">
                            {#each themeItems as item (item.value)}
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

            <div class="setting-row">
                <div>
                    <div class="label">AMOLED black</div>
                    <div class="desc">Pure black surfaces in dark mode. Saves battery on OLED screens.</div>
                </div>
                <Switch.Root
                    class="dp-switch"
                    checked={appStore.amoled}
                    aria-label="AMOLED black"
                    onCheckedChange={(checked) => appStore.setAmoled(checked)}
                >
                    <Switch.Thumb class="dp-switch-thumb" />
                </Switch.Root>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Dynamic album cover accent</div>
                    <div class="desc">Automatically adapt accent color to the current album art.</div>
                </div>
                <Switch.Root
                    class="dp-switch"
                    checked={appStore.settings.followAlbumCoverColor}
                    aria-label="Dynamic album cover accent"
                    onCheckedChange={(checked) =>
                        void appStore.updateSettings({ followAlbumCoverColor: checked })}
                >
                    <Switch.Thumb class="dp-switch-thumb" />
                </Switch.Root>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Fallback accent color</div>
                    <div class="desc">Used when no cover art is active or dynamic accent is off.</div>
                </div>
                <div class="swatches">
                    {#each accentSwatches as hex (hex)}
                        <button
                            class="swatch"
                            class:selected={appStore.settings.accentColor.toLowerCase() ===
                                hex.toLowerCase()}
                            style="background:{hex}"
                            aria-label={`Accent color ${hex}`}
                            onclick={() => void appStore.updateSettings({ accentColor: hex })}
                        ></button>
                    {/each}
                </div>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Now Playing backdrop</div>
                    <div class="desc">Choose blurred album art, ambient accent gradient, or minimal solid.</div>
                </div>
                <Select.Root
                    type="single"
                    value={appStore.nowPlayingBackdrop}
                    items={backdropItems}
                    onValueChange={(val) => {
                        appStore.setNowPlayingBackdrop(val as NowPlayingBackdropMode);
                    }}
                >
                    <Select.Trigger class="dopamine-select-trigger" aria-label="Now Playing backdrop">
                        <span>{backdropLabel}</span>
                        <ChevronDown size={13} />
                    </Select.Trigger>
                    <Select.Portal>
                        <Select.Content class="dopamine-menu-content" sideOffset={4} align="end">
                            {#each backdropItems as item (item.value)}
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

            <div class="setting-row">
                <div>
                    <div class="label">Cover art style</div>
                    <div class="desc">Switch between softly rounded corners or sharp square sleeves.</div>
                </div>
                <Select.Root
                    type="single"
                    value={appStore.coverStyle}
                    items={coverStyleItems}
                    onValueChange={(val) => {
                        appStore.setCoverStyle(val as CoverStyle);
                    }}
                >
                    <Select.Trigger class="dopamine-select-trigger" aria-label="Cover art style">
                        <span>{coverStyleLabel}</span>
                        <ChevronDown size={13} />
                    </Select.Trigger>
                    <Select.Portal>
                        <Select.Content class="dopamine-menu-content" sideOffset={4} align="end">
                            {#each coverStyleItems as item (item.value)}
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
        </div>

        <div class="card">
            <h2>Integrations &amp; online metadata</h2>

            <div class="setting-row">
                <div>
                    <div class="label">Discord Rich Presence</div>
                    <div class="desc">Show your currently playing track and album cover on Discord.</div>
                </div>
                <Switch.Root
                    class="dp-switch"
                    checked={appStore.settings.enableDiscordRichPresence}
                    aria-label="Discord Rich Presence"
                    onCheckedChange={(checked) =>
                        void appStore.updateSettings({ enableDiscordRichPresence: checked })}
                >
                    <Switch.Thumb class="dp-switch-thumb" />
                </Switch.Root>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Download lyrics online (LRCLIB)</div>
                    <div class="desc">Fetch synced lyrics when not embedded or in a local .lrc file.</div>
                </div>
                <Switch.Root
                    class="dp-switch"
                    checked={appStore.settings.downloadLyricsOnline}
                    aria-label="Download lyrics online"
                    onCheckedChange={(checked) =>
                        void appStore.updateSettings({ downloadLyricsOnline: checked })}
                >
                    <Switch.Thumb class="dp-switch-thumb" />
                </Switch.Root>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Auto-save downloaded lyrics to .lrc</div>
                    <div class="desc">Save fetched synced lyrics next to the audio file for offline use.</div>
                </div>
                <Switch.Root
                    class="dp-switch"
                    checked={appStore.settings.saveLyricsToLrc}
                    aria-label="Auto-save downloaded lyrics"
                    onCheckedChange={(checked) =>
                        void appStore.updateSettings({ saveLyricsToLrc: checked })}
                >
                    <Switch.Thumb class="dp-switch-thumb" />
                </Switch.Root>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Artist info &amp; similar artists</div>
                    <div class="desc">Fetch artist portraits, biographies, and similar artists.</div>
                </div>
                <Switch.Root
                    class="dp-switch"
                    checked={appStore.settings.downloadArtistInformation}
                    aria-label="Artist info and similar artists"
                    onCheckedChange={(checked) =>
                        void appStore.updateSettings({ downloadArtistInformation: checked })}
                >
                    <Switch.Thumb class="dp-switch-thumb" />
                </Switch.Root>
            </div>
        </div>

        <div class="card">
            <h2>Playback &amp; experience</h2>

            <div class="setting-row">
                <div>
                    <div class="label">Real-time FFT visualizer</div>
                    <div class="desc">Enable the spectrum visualizer tab in Now Playing.</div>
                </div>
                <Switch.Root
                    class="dp-switch"
                    checked={appStore.settings.showVisualizer}
                    aria-label="Real-time FFT visualizer"
                    onCheckedChange={(checked) =>
                        void appStore.updateSettings({ showVisualizer: checked })}
                >
                    <Switch.Thumb class="dp-switch-thumb" />
                </Switch.Root>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Gapless playback</div>
                    <div class="desc">Preload the next track in the queue for seamless transitions.</div>
                </div>
                <Switch.Root
                    class="dp-switch"
                    checked={appStore.settings.gaplessPlayback}
                    aria-label="Gapless playback"
                    onCheckedChange={(checked) =>
                        void appStore.updateSettings({ gaplessPlayback: checked })}
                >
                    <Switch.Thumb class="dp-switch-thumb" />
                </Switch.Root>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">ReplayGain</div>
                    <div class="desc">Normalize perceived loudness across tracks or albums.</div>
                </div>
                <Select.Root
                    type="single"
                    value={appStore.settings.replayGainMode}
                    items={replayGainItems}
                    onValueChange={(val) => {
                        void appStore.updateSettings({
                            replayGainMode: val as 'off' | 'track' | 'album',
                        });
                    }}
                >
                    <Select.Trigger class="dopamine-select-trigger" aria-label="ReplayGain">
                        <span>{replayGainLabel}</span>
                        <ChevronDown size={13} />
                    </Select.Trigger>
                    <Select.Portal>
                        <Select.Content class="dopamine-menu-content" sideOffset={4} align="end">
                            {#each replayGainItems as item (item.value)}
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
        </div>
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
        max-width: 100%;
        min-width: 0;
        overflow-y: auto;
        overflow-x: clip;
        padding: 20px 26px 36px;
        background: transparent;
    }

    .settings-inner {
        max-width: 740px;
        width: 100%;
        min-width: 0;
        margin: 0 auto;
        display: flex;
        flex-direction: column;
        gap: 16px;
    }

    .settings-head {
        display: flex;
        align-items: center;
        gap: 12px;
    }

    .back-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 5px 10px;
        border-radius: var(--radius-sm);
        background: var(--bg-side-pane);
        color: var(--text-secondary);
        font-size: 12.5px;
    }

    .back-btn:hover {
        color: var(--text-primary);
        background: var(--bg-elevated);
    }

    .status-pill {
        font-size: 11.5px;
        color: var(--accent-text);
        background: var(--accent-soft);
        padding: 2px 9px;
        border-radius: 999px;
        white-space: nowrap;
        flex-shrink: 0;
    }

    h1 {
        font-size: 24px;
        font-weight: 300;
        letter-spacing: -0.02em;
    }

    h2 {
        font-size: 15.5px;
        font-weight: 400;
        letter-spacing: -0.01em;
    }

    .card {
        background: var(--bg-side-pane);
        border-radius: var(--radius-md);
        padding: 18px 20px;
        display: flex;
        flex-direction: column;
        gap: 14px;
        min-width: 0;
        max-width: 100%;
        overflow: hidden;
    }

    .card-head-title {
        min-width: 0;
        flex: 1;
    }

    .card-title-row {
        display: flex;
        align-items: center;
        flex-wrap: wrap;
        gap: 8px;
    }

    .folder-cta-row {
        display: flex;
        align-items: center;
        gap: 8px;
        flex-shrink: 0;
    }

    .manual-toggle-btn {
        border: 1px solid var(--border-subtle);
        background: var(--bg-primary);
    }

    .manual-toggle-btn:hover,
    .manual-toggle-btn.active {
        border-color: var(--accent-text);
        color: var(--accent-text);
    }

    .preset-block {
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding-top: 10px;
        border-top: 1px solid var(--border-subtle);
        min-width: 0;
    }

    .preset-grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(156px, 1fr));
        gap: 8px;
        margin-top: 8px;
        min-width: 0;
    }

    .preset-chip {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 9px 11px;
        border-radius: var(--radius-md);
        background: var(--bg-primary);
        border: 1px solid transparent;
        text-align: left;
        min-width: 0;
        overflow: hidden;
    }

    .preset-chip:hover {
        background: var(--bg-elevated);
    }

    .preset-chip.active {
        background: var(--accent-soft);
        border-color: var(--accent-ring);
    }

    .preset-orb {
        width: 22px;
        height: 22px;
        border-radius: 50%;
        flex-shrink: 0;
        box-shadow: var(--shadow-sm);
    }

    .preset-meta {
        display: flex;
        flex-direction: column;
        min-width: 0;
        gap: 1px;
    }

    .preset-name {
        font-size: 13px;
        font-weight: 500;
        color: var(--text-primary);
    }

    .preset-desc {
        font-size: 11px;
        color: var(--text-muted);
    }

    .card-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
    }

    .card-head p {
        font-size: 12px;
        color: var(--text-muted);
        margin-top: 2px;
    }

    .primary-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 6px 14px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12.5px;
        font-weight: 500;
        flex-shrink: 0;
    }

    .primary-btn:hover:not(:disabled) {
        background: var(--accent-color-hover);
    }

    .folder-form {
        display: flex;
        gap: 8px;
    }

    .text-input {
        flex: 1;
        height: 34px;
        padding: 0 11px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-primary);
        outline: none;
    }

    .text-input:focus {
        border-color: var(--accent-text);
    }

    .secondary-btn {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 0 12px;
        border-radius: var(--radius-sm);
        background: var(--bg-elevated);
        border: 1px solid var(--border-subtle);
        font-size: 12.5px;
        font-weight: 500;
    }

    .secondary-btn:hover:not(:disabled) {
        border-color: var(--accent-text);
    }

    .folder-list {
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .folder-item {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
        padding: 7px 10px;
        border-radius: var(--radius-sm);
        background: var(--bg-primary);
        border: 1px solid var(--border-subtle);
        font-size: 12.5px;
    }

    .icon-btn {
        width: 28px;
        height: 28px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }

    .icon-btn.danger:hover {
        background: var(--bg-hover);
        color: var(--color-danger);
    }

    .muted-note {
        font-size: 12.5px;
        color: var(--text-muted);
    }

    .setting-row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
        padding-top: 10px;
        border-top: 1px solid var(--border-subtle);
    }

    .label {
        font-size: 13px;
        font-weight: 500;
    }

    .desc {
        font-size: 12px;
        color: var(--text-muted);
    }

    /* bits-ui Switch */
    .setting-row :global(.dp-switch) {
        position: relative;
        width: 38px;
        height: 22px;
        border-radius: 999px;
        background: var(--bg-elevated);
        border: 1px solid var(--border-strong);
        flex-shrink: 0;
        padding: 2px;
        display: inline-flex;
        align-items: center;
        transition:
            background-color 180ms var(--ease-out-quart),
            border-color 180ms var(--ease-out-quart);
    }

    .setting-row :global(.dp-switch[data-state='checked']) {
        background: var(--accent-color);
        border-color: var(--accent-text);
    }

    .setting-row :global(.dp-switch-thumb) {
        display: block;
        width: 16px;
        height: 16px;
        border-radius: 50%;
        background: var(--text-secondary);
        transform: translateX(0);
        transition:
            transform 180ms var(--ease-out-quart),
            background-color 180ms var(--ease-out-quart);
    }

    .setting-row :global(.dp-switch[data-state='checked'] .dp-switch-thumb) {
        transform: translateX(16px);
        background: var(--color-on-accent);
    }

    .swatches {
        display: flex;
        align-items: center;
        gap: 8px;
    }

    .swatch {
        width: 21px;
        height: 21px;
        border-radius: 50%;
        border: 2px solid transparent;
    }

    .swatch.selected {
        border-color: var(--text-primary);
        transform: scale(1.12);
    }

    :global(.spin) {
        animation: spin 1s linear infinite;
    }

    @keyframes spin {
        to {
            transform: rotate(360deg);
        }
    }

    @media (max-width: 768px) {
        .settings-view {
            padding: 16px 16px 28px;
        }

        .settings-head {
            display: none;
        }

        .card {
            padding: 16px;
        }

        .card-head {
            flex-direction: column;
            align-items: stretch;
        }

        .folder-cta-row {
            width: 100%;
            flex-wrap: wrap;
        }

        .folder-cta-row .primary-btn {
            flex: 1;
            justify-content: center;
        }

        .primary-btn,
        .secondary-btn,
        .back-btn {
            min-height: 40px;
        }

        .manual-toggle-btn {
            width: 40px;
            height: 40px;
        }

        .text-input {
            height: 40px;
            font-size: 14px;
            min-width: 0;
        }

        .preset-grid {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }

        .setting-row {
            flex-wrap: wrap;
            gap: 10px;
        }

        .swatches {
            flex-wrap: wrap;
            gap: 10px;
        }

        .swatch {
            width: 28px;
            height: 28px;
        }
    }

    @media (max-width: 560px) {
        .preset-grid {
            grid-template-columns: 1fr;
        }
    }
</style>
