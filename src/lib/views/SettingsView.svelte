<script lang="ts">
    import { FolderPlus, RefreshCw, Trash2 } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';

    let newFolderPath = $state('');

    const accentSwatches = [
        '#1d7dd4',
        '#7c3aed',
        '#ec4899',
        '#e11d48',
        '#f97316',
        '#eab308',
        '#10b981',
        '#06b6d4',
    ];

    async function handleAddFolder(e: Event) {
        e.preventDefault();
        if (!newFolderPath.trim()) return;
        const p = newFolderPath.trim();
        newFolderPath = '';
        await appStore.addMusicFolder(p);
    }
</script>

<section class="settings-view">
    <div class="settings-inner">
        <h1>Settings</h1>

        <div class="card">
            <div class="card-head">
                <div>
                    <h2>Music Folders &amp; Indexing</h2>
                    <p>Manage directories scanned into your Dopamine library.</p>
                </div>
                <button
                    class="primary-btn accent-transition"
                    disabled={appStore.isIndexing}
                    onclick={() => void appStore.reindexLibrary()}
                >
                    <RefreshCw size={14} class={appStore.isIndexing ? 'spin' : ''} />
                    <span>{appStore.isIndexing ? 'Indexing…' : 'Re-index Library'}</span>
                </button>
            </div>

            <form class="folder-form" onsubmit={handleAddFolder}>
                <input
                    type="text"
                    class="text-input"
                    placeholder="Add folder path (e.g. C:\Users\You\Music)"
                    bind:value={newFolderPath}
                />
                <button
                    type="submit"
                    class="secondary-btn"
                    disabled={!newFolderPath.trim()}
                >
                    <FolderPlus size={14} />
                    <span>Add</span>
                </button>
            </form>

            {#if appStore.folders.length > 0}
                <div class="folder-list">
                    {#each appStore.folders as folder (folder.id)}
                        <div class="folder-item">
                            <span class="truncate">{folder.path}</span>
                            <button
                                class="icon-btn danger"
                                title="Remove folder"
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

            <div class="setting-row">
                <div>
                    <div class="label">Theme</div>
                    <div class="desc">Choose dark, light, or follow your OS theme.</div>
                </div>
                <select
                    class="select-input"
                    value={appStore.settings.theme}
                    onchange={(e) => {
                        const val = e.currentTarget.value as 'dark' | 'light' | 'system';
                        void appStore.updateSettings({ theme: val });
                    }}
                >
                    <option value="dark">Dark</option>
                    <option value="light">Light</option>
                    <option value="system">System</option>
                </select>
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Dynamic Album Cover Accent</div>
                    <div class="desc">Automatically adapt accent color to the current album art.</div>
                </div>
                <input
                    type="checkbox"
                    class="toggle"
                    checked={appStore.settings.followAlbumCoverColor}
                    onchange={(e) =>
                        void appStore.updateSettings({
                            followAlbumCoverColor: e.currentTarget.checked,
                        })}
                />
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Fallback Accent Color</div>
                    <div class="desc">Used when no cover art is active or dynamic accent is off.</div>
                </div>
                <div class="swatches">
                    {#each accentSwatches as hex (hex)}
                        <button
                            class="swatch"
                            class:selected={appStore.settings.accentColor.toLowerCase() ===
                                hex.toLowerCase()}
                            style="background:{hex}"
                            title={hex}
                            aria-label={`Accent color ${hex}`}
                            onclick={() => void appStore.updateSettings({ accentColor: hex })}
                        ></button>
                    {/each}
                </div>
            </div>
        </div>

        <div class="card">
            <h2>Integrations &amp; Online Metadata</h2>

            <div class="setting-row">
                <div>
                    <div class="label">Discord Rich Presence</div>
                    <div class="desc">Show your currently playing track and album cover on Discord.</div>
                </div>
                <input
                    type="checkbox"
                    class="toggle"
                    checked={appStore.settings.enableDiscordRichPresence}
                    onchange={(e) =>
                        void appStore.updateSettings({
                            enableDiscordRichPresence: e.currentTarget.checked,
                        })}
                />
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Download Lyrics Online (LRCLIB)</div>
                    <div class="desc">Fetch synced lyrics when not embedded or in a local .lrc file.</div>
                </div>
                <input
                    type="checkbox"
                    class="toggle"
                    checked={appStore.settings.downloadLyricsOnline}
                    onchange={(e) =>
                        void appStore.updateSettings({
                            downloadLyricsOnline: e.currentTarget.checked,
                        })}
                />
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Auto-save Downloaded Lyrics to .lrc</div>
                    <div class="desc">Save fetched synced lyrics next to the audio file for offline use.</div>
                </div>
                <input
                    type="checkbox"
                    class="toggle"
                    checked={appStore.settings.saveLyricsToLrc}
                    onchange={(e) =>
                        void appStore.updateSettings({
                            saveLyricsToLrc: e.currentTarget.checked,
                        })}
                />
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Artist Info &amp; Similar Artists</div>
                    <div class="desc">Fetch artist portraits, biographies, and similar artists.</div>
                </div>
                <input
                    type="checkbox"
                    class="toggle"
                    checked={appStore.settings.downloadArtistInformation}
                    onchange={(e) =>
                        void appStore.updateSettings({
                            downloadArtistInformation: e.currentTarget.checked,
                        })}
                />
            </div>
        </div>

        <div class="card">
            <h2>Playback &amp; Experience</h2>

            <div class="setting-row">
                <div>
                    <div class="label">Real-Time FFT Visualizer</div>
                    <div class="desc">Enable the spectrum visualizer tab in Now Playing.</div>
                </div>
                <input
                    type="checkbox"
                    class="toggle"
                    checked={appStore.settings.showVisualizer}
                    onchange={(e) =>
                        void appStore.updateSettings({
                            showVisualizer: e.currentTarget.checked,
                        })}
                />
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">Gapless Playback</div>
                    <div class="desc">Preload the next track in the queue for seamless transitions.</div>
                </div>
                <input
                    type="checkbox"
                    class="toggle"
                    checked={appStore.settings.gaplessPlayback}
                    onchange={(e) =>
                        void appStore.updateSettings({
                            gaplessPlayback: e.currentTarget.checked,
                        })}
                />
            </div>

            <div class="setting-row">
                <div>
                    <div class="label">ReplayGain</div>
                    <div class="desc">Normalize perceived loudness across tracks or albums.</div>
                </div>
                <select
                    class="select-input"
                    value={appStore.settings.replayGainMode}
                    onchange={(e) => {
                        const val = e.currentTarget.value as 'off' | 'track' | 'album';
                        void appStore.updateSettings({ replayGainMode: val });
                    }}
                >
                    <option value="off">Off</option>
                    <option value="track">Track</option>
                    <option value="album">Album</option>
                </select>
            </div>
        </div>
    </div>
</section>

<style>
    .settings-view {
        height: 100%;
        overflow-y: auto;
        padding: 22px 26px 36px;
    }

    .settings-inner {
        max-width: 760px;
        margin: 0 auto;
        display: flex;
        flex-direction: column;
        gap: 18px;
    }

    h1 {
        font-size: 22px;
        font-weight: 700;
        letter-spacing: -0.02em;
    }

    h2 {
        font-size: 15px;
        font-weight: 600;
    }

    .card {
        background: var(--bg-card);
        border: 1px solid var(--border-subtle);
        border-radius: var(--radius-lg);
        padding: 18px 20px;
        display: flex;
        flex-direction: column;
        gap: 14px;
    }

    .card-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
    }

    .card-head p {
        font-size: 12.5px;
        color: var(--text-muted);
        margin-top: 2px;
    }

    .primary-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 7px 14px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: #ffffff;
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
        border-color: var(--accent-color);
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
        border-color: var(--accent-color);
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
        padding: 8px 10px;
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
        color: #ef4444;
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
        font-size: 13.5px;
        font-weight: 500;
    }

    .desc {
        font-size: 12px;
        color: var(--text-muted);
    }

    .select-input {
        height: 32px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-primary);
        outline: none;
    }

    .toggle {
        width: 18px;
        height: 18px;
        accent-color: var(--accent-color);
        cursor: pointer;
    }

    .swatches {
        display: flex;
        align-items: center;
        gap: 8px;
    }

    .swatch {
        width: 22px;
        height: 22px;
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
</style>
