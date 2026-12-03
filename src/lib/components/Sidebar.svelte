<script lang="ts">
    import {
        AudioLines,
        Disc3,
        FolderOpen,
        ListMusic,
        Mic2,
        Music,
        RefreshCw,
        Settings,
        Tag,
    } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';
    import type { NavSection } from '../types';

    interface NavItem {
        id: NavSection;
        label: string;
        count?: number;
    }

    let libraryItems = $derived<NavItem[]>([
        { id: 'albums', label: 'Albums', count: appStore.albums.length },
        { id: 'artists', label: 'Artists', count: appStore.artists.length },
        { id: 'tracks', label: 'Tracks', count: appStore.tracks.length },
        { id: 'genres', label: 'Genres', count: appStore.genres.length },
        { id: 'folders', label: 'Folders', count: appStore.folders.length },
        {
            id: 'playlists',
            label: 'Playlists',
            count: appStore.customPlaylists.length + appStore.backendPlaylists.length,
        },
    ]);
</script>

<aside class="sidebar">
    <div class="nav-group">
        <div class="group-label">Library</div>
        {#each libraryItems as item (item.id)}
            <button
                class="nav-item accent-transition"
                class:active={appStore.activeSection === item.id}
                onclick={() => appStore.setSection(item.id)}
            >
                <span class="nav-icon">
                    {#if item.id === 'albums'}
                        <Disc3 size={17} />
                    {:else if item.id === 'artists'}
                        <Mic2 size={17} />
                    {:else if item.id === 'tracks'}
                        <Music size={17} />
                    {:else if item.id === 'genres'}
                        <Tag size={17} />
                    {:else if item.id === 'folders'}
                        <FolderOpen size={17} />
                    {:else}
                        <ListMusic size={17} />
                    {/if}
                </span>
                <span class="nav-label">{item.label}</span>
                {#if item.count !== undefined && item.count > 0}
                    <span class="badge">{item.count}</span>
                {/if}
            </button>
        {/each}
    </div>

    <div class="nav-group">
        <div class="group-label">Experience</div>
        <button
            class="nav-item accent-transition"
            class:active={appStore.activeSection === 'now-playing'}
            onclick={() => appStore.openNowPlaying()}
        >
            <span class="nav-icon">
                <AudioLines size={17} />
            </span>
            <span class="nav-label">Now Playing</span>
            {#if appStore.playback.isPlaying && !appStore.playback.isPaused}
                <span class="live-dot accent-transition" title="Playing"></span>
            {/if}
        </button>

        <button
            class="nav-item accent-transition"
            class:active={appStore.activeSection === 'settings'}
            onclick={() => appStore.setSection('settings')}
        >
            <span class="nav-icon">
                <Settings size={17} />
            </span>
            <span class="nav-label">Settings</span>
        </button>
    </div>

    <div class="sidebar-footer">
        <button
            class="reindex-btn"
            disabled={appStore.isIndexing}
            onclick={() => void appStore.reindexLibrary()}
        >
            <span class:spin={appStore.isIndexing} class="spin-wrap">
                <RefreshCw size={14} />
            </span>
            <span>{appStore.isIndexing ? 'Indexing…' : 'Refresh Library'}</span>
        </button>
        {#if appStore.statusMessage}
            <p class="status-text truncate" title={appStore.statusMessage}>
                {appStore.statusMessage}
            </p>
        {/if}
    </div>
</aside>

<style>
    .sidebar {
        width: 210px;
        flex-shrink: 0;
        background: var(--bg-secondary);
        border-right: 1px solid var(--border-subtle);
        display: flex;
        flex-direction: column;
        padding: 12px 10px;
        gap: 18px;
        overflow-y: auto;
    }

    .nav-group {
        display: flex;
        flex-direction: column;
        gap: 3px;
    }

    .group-label {
        font-size: 11px;
        font-weight: 600;
        text-transform: uppercase;
        letter-spacing: 0.06em;
        color: var(--text-muted);
        padding: 4px 10px 6px;
    }

    .nav-item {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 8px 10px;
        border-radius: var(--radius-sm);
        color: var(--text-secondary);
        font-weight: 500;
        text-align: left;
    }

    .nav-item:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .nav-item.active {
        background: var(--accent-color-muted);
        color: var(--accent-color);
    }

    .nav-icon {
        display: grid;
        place-items: center;
        flex-shrink: 0;
    }

    .nav-label {
        flex: 1;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .badge {
        font-size: 11px;
        color: var(--text-muted);
        background: var(--bg-hover);
        padding: 1px 6px;
        border-radius: 999px;
    }

    .nav-item.active .badge {
        color: var(--accent-color);
        background: var(--accent-color-subtle);
    }

    .live-dot {
        width: 7px;
        height: 7px;
        border-radius: 50%;
        background: var(--accent-color);
        box-shadow: 0 0 8px var(--accent-color);
    }

    .sidebar-footer {
        margin-top: auto;
        padding-top: 10px;
        border-top: 1px solid var(--border-subtle);
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .reindex-btn {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 7px;
        padding: 7px 10px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-primary);
        color: var(--text-secondary);
        font-size: 12.5px;
        font-weight: 500;
    }

    .reindex-btn:hover:not(:disabled) {
        border-color: var(--accent-color);
        color: var(--text-primary);
    }

    .spin-wrap {
        display: grid;
        place-items: center;
    }

    .spin {
        animation: spin 1s linear infinite;
    }

    .status-text {
        font-size: 11.5px;
        color: var(--text-muted);
        padding: 0 4px;
    }

    @keyframes spin {
        from {
            transform: rotate(0deg);
        }
        to {
            transform: rotate(360deg);
        }
    }
</style>
