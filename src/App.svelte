<script lang="ts">
    import { onDestroy, onMount } from 'svelte';
    import PlaybackBar from './lib/components/PlaybackBar.svelte';
    import QueueDrawer from './lib/components/QueueDrawer.svelte';
    import Sidebar from './lib/components/Sidebar.svelte';
    import Titlebar from './lib/components/Titlebar.svelte';
    import { appStore } from './lib/stores/app.svelte';
    import AlbumsView from './lib/views/AlbumsView.svelte';
    import ArtistsView from './lib/views/ArtistsView.svelte';
    import FoldersView from './lib/views/FoldersView.svelte';
    import GenresView from './lib/views/GenresView.svelte';
    import NowPlayingView from './lib/views/NowPlayingView.svelte';
    import PlaylistsView from './lib/views/PlaylistsView.svelte';
    import SettingsView from './lib/views/SettingsView.svelte';
    import TracksView from './lib/views/TracksView.svelte';

    onMount(() => {
        void appStore.init();
    });

    onDestroy(() => {
        appStore.destroy();
    });

    $effect(() => {
        // Keep DOM theme & --accent-color synced whenever reactive values change
        void appStore.effectiveTheme;
        void appStore.activeAccentColor;
        appStore.applyThemeToDom();
    });

    function handleGlobalKeydown(e: KeyboardEvent) {
        const tag = (e.target as HTMLElement | null)?.tagName;
        if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
        if (e.code === 'Space') {
            e.preventDefault();
            void appStore.togglePlayPause();
        }
    }
</script>

<svelte:window onkeydown={handleGlobalKeydown} />

<div class="app-shell">
    <Titlebar />

    <div class="workspace">
        <Sidebar />

        <main class="main-stage">
            {#if appStore.errorMessage}
                <div class="error-banner" role="alert">
                    <span class="truncate">{appStore.errorMessage}</span>
                    <button
                        class="dismiss-btn"
                        onclick={() => {
                            appStore.errorMessage = null;
                        }}
                    >
                        Dismiss
                    </button>
                </div>
            {/if}

            <div class="view-container">
                {#if appStore.activeSection === 'albums'}
                    <AlbumsView />
                {:else if appStore.activeSection === 'artists'}
                    <ArtistsView />
                {:else if appStore.activeSection === 'tracks'}
                    <TracksView />
                {:else if appStore.activeSection === 'genres'}
                    <GenresView />
                {:else if appStore.activeSection === 'folders'}
                    <FoldersView />
                {:else if appStore.activeSection === 'playlists'}
                    <PlaylistsView />
                {:else if appStore.activeSection === 'now-playing'}
                    <NowPlayingView />
                {:else if appStore.activeSection === 'settings'}
                    <SettingsView />
                {/if}
            </div>
        </main>

        <QueueDrawer />
    </div>

    <PlaybackBar />
</div>

<style>
    .app-shell {
        width: 100%;
        height: 100%;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        background: var(--bg-primary);
    }

    .workspace {
        flex: 1;
        min-height: 0;
        display: flex;
        overflow: hidden;
    }

    .main-stage {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        background: var(--bg-primary);
    }

    .error-banner {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding: 8px 16px;
        background: rgba(239, 68, 68, 0.14);
        border-bottom: 1px solid rgba(239, 68, 68, 0.32);
        color: #fca5a5;
        font-size: 12.5px;
        flex-shrink: 0;
    }

    .dismiss-btn {
        font-size: 12px;
        font-weight: 600;
        color: inherit;
        padding: 2px 8px;
        border-radius: var(--radius-sm);
    }

    .dismiss-btn:hover {
        background: rgba(239, 68, 68, 0.2);
    }

    .view-container {
        flex: 1;
        min-height: 0;
        overflow: hidden;
    }
</style>
