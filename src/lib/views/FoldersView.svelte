<script lang="ts">
    import { FolderOpen, FolderPlus, Play, Trash2 } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Folder, Track } from '../types';
    import TracksView from './TracksView.svelte';

    let newFolderPath = $state('');
    let folders = $derived(appStore.filteredFolders);

    let selectedFolder = $derived<Folder | null>(
        appStore.selectedFolderPath
            ? appStore.folders.find((f) => f.path === appStore.selectedFolderPath) ?? null
            : null,
    );

    function normalizePath(p: string): string {
        return p.replace(/\\/g, '/').toLowerCase();
    }

    function getFolderTracks(folderPath: string): Track[] {
        const prefix = normalizePath(folderPath);
        return appStore.tracks.filter((t) => normalizePath(t.path).startsWith(prefix));
    }

    let selectedFolderTracks = $derived<Track[]>(
        selectedFolder ? getFolderTracks(selectedFolder.path) : [],
    );

    async function handleAddFolder(e: Event) {
        e.preventDefault();
        if (!newFolderPath.trim()) return;
        const path = newFolderPath.trim();
        newFolderPath = '';
        await appStore.addMusicFolder(path);
    }
</script>

{#if selectedFolder}
    <TracksView
        tracks={selectedFolderTracks}
        title={selectedFolder.path}
        subtitle={`${selectedFolderTracks.length} track${selectedFolderTracks.length === 1 ? '' : 's'}`}
        onBack={() => {
            appStore.selectedFolderPath = null;
        }}
    />
{:else}
    <section class="folders-view">
        <div class="view-header">
            <div>
                <h1>Folders</h1>
                <p class="sub">{folders.length} monitored music folder{folders.length === 1 ? '' : 's'}</p>
            </div>
        </div>

        <form class="add-form" onsubmit={handleAddFolder}>
            <input
                type="text"
                class="path-input"
                placeholder="Enter music folder path (e.g. C:\Users\You\Music)"
                bind:value={newFolderPath}
            />
            <button type="submit" class="add-btn accent-transition" disabled={!newFolderPath.trim()}>
                <FolderPlus size={15} />
                <span>Add Folder</span>
            </button>
        </form>

        {#if folders.length === 0}
            <div class="empty">
                No music folders added yet. Enter a folder path above to index your audio files.
            </div>
        {:else}
            <div class="folder-list">
                {#each folders as folder (folder.id)}
                    {@const count = getFolderTracks(folder.path).length}
                    <div
                        class="folder-row"
                        role="button"
                        tabindex="0"
                        onclick={() => {
                            appStore.selectedFolderPath = folder.path;
                        }}
                        onkeydown={(e) => {
                            if (e.key === 'Enter') appStore.selectedFolderPath = folder.path;
                        }}
                    >
                        <div class="folder-icon">
                            <FolderOpen size={18} />
                        </div>
                        <div class="folder-meta">
                            <div class="folder-path truncate" title={folder.path}>{folder.path}</div>
                            <div class="folder-sub">{count} track{count === 1 ? '' : 's'}</div>
                        </div>
                        <div
                            class="row-actions"
                            role="presentation"
                            onclick={(e) => e.stopPropagation()}
                        >
                            {#if count > 0}
                                <button
                                    class="icon-btn"
                                    title="Play folder"
                                    aria-label="Play folder"
                                    onclick={() => {
                                        const list = getFolderTracks(folder.path);
                                        if (list.length > 0) void appStore.playTracks(list, 0);
                                    }}
                                >
                                    <Play size={14} fill="currentColor" />
                                </button>
                            {/if}
                            <button
                                class="icon-btn danger"
                                title="Remove folder"
                                aria-label="Remove folder"
                                onclick={() => void appStore.removeMusicFolder(folder.id)}
                            >
                                <Trash2 size={14} />
                            </button>
                        </div>
                    </div>
                {/each}
            </div>
        {/if}
    </section>
{/if}

<style>
    .folders-view {
        display: flex;
        flex-direction: column;
        height: 100%;
        padding: 18px 22px;
        overflow-y: auto;
        gap: 16px;
    }

    h1 {
        font-size: 20px;
        font-weight: 700;
        letter-spacing: -0.02em;
    }

    .sub {
        font-size: 12.5px;
        color: var(--text-muted);
    }

    .add-form {
        display: flex;
        gap: 8px;
        max-width: 680px;
    }

    .path-input {
        flex: 1;
        height: 36px;
        padding: 0 12px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-secondary);
        outline: none;
    }

    .path-input:focus {
        border-color: var(--accent-color);
    }

    .add-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 0 14px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: #ffffff;
        font-weight: 500;
    }

    .add-btn:hover:not(:disabled) {
        background: var(--accent-color-hover);
    }

    .folder-list {
        display: flex;
        flex-direction: column;
        gap: 8px;
        max-width: 780px;
    }

    .folder-row {
        display: flex;
        align-items: center;
        gap: 12px;
        padding: 12px 14px;
        border-radius: var(--radius-md);
        background: var(--bg-card);
        border: 1px solid var(--border-subtle);
        cursor: pointer;
    }

    .folder-row:hover {
        background: var(--bg-hover);
        border-color: var(--border-strong);
    }

    .folder-icon {
        width: 36px;
        height: 36px;
        border-radius: var(--radius-sm);
        background: var(--accent-color-muted);
        color: var(--accent-color);
        display: grid;
        place-items: center;
        flex-shrink: 0;
    }

    .folder-meta {
        flex: 1;
        min-width: 0;
    }

    .folder-path {
        font-weight: 500;
        font-size: 13.5px;
    }

    .folder-sub {
        font-size: 12px;
        color: var(--text-muted);
    }

    .row-actions {
        display: flex;
        align-items: center;
        gap: 4px;
    }

    .icon-btn {
        width: 30px;
        height: 30px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .icon-btn:hover {
        background: var(--bg-active);
        color: var(--text-primary);
    }

    .icon-btn.danger:hover {
        color: #ef4444;
    }

    .empty {
        flex: 1;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        text-align: center;
    }
</style>
