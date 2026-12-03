<script lang="ts">
    import { Tooltip } from 'bits-ui';
    import { onDestroy, onMount } from 'svelte';
    import PlaybackBar from './lib/components/PlaybackBar.svelte';
    import QueueDrawer from './lib/components/QueueDrawer.svelte';
    import Titlebar from './lib/components/Titlebar.svelte';
    import { appStore } from './lib/stores/app.svelte';
    import type { NavSection } from './lib/types';
    import AlbumsView from './lib/views/AlbumsView.svelte';
    import ArtistsView from './lib/views/ArtistsView.svelte';
    import FoldersView from './lib/views/FoldersView.svelte';
    import GenresView from './lib/views/GenresView.svelte';
    import NowPlayingView from './lib/views/NowPlayingView.svelte';
    import PlaylistsView from './lib/views/PlaylistsView.svelte';
    import SettingsView from './lib/views/SettingsView.svelte';
    import TracksView from './lib/views/TracksView.svelte';

    let lastCollectionSection = $state<NavSection>('artists');

    onMount(() => {
        appStore.setSection('artists');
        void appStore.init();
    });

    onDestroy(() => {
        appStore.destroy();
    });

    $effect(() => {
        const sec = appStore.activeSection;
        if (sec !== 'now-playing' && sec !== 'settings') {
            lastCollectionSection = sec;
        }
    });

    $effect(() => {
        void appStore.effectiveTheme;
        void appStore.themePresetId;
        void appStore.activeAccentColor;
        appStore.applyThemeToDom();
    });

    function toggleSettings() {
        if (appStore.activeSection === 'settings') {
            appStore.setSection(lastCollectionSection);
        } else {
            appStore.setSection('settings');
        }
    }

    function exitNowPlaying() {
        appStore.setSection(lastCollectionSection);
    }

    function handleGlobalKeydown(e: KeyboardEvent) {
        const tag = (e.target as HTMLElement | null)?.tagName;
        if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
        if (e.code === 'Space') {
            e.preventDefault();
            void appStore.togglePlayPause();
        } else if (e.key === 'Escape') {
            if (appStore.activeSection === 'now-playing') {
                exitNowPlaying();
            } else if (appStore.activeSection === 'settings') {
                appStore.setSection(lastCollectionSection);
            } else if (appStore.queueDrawerOpen) {
                appStore.queueDrawerOpen = false;
            }
        }
    }
</script>

<svelte:window onkeydown={handleGlobalKeydown} />

<Tooltip.Provider delayDuration={150}>
    {#if appStore.activeSection === 'now-playing'}
        <NowPlayingView onBack={exitNowPlaying} />
    {:else}
        <div class="app-shell">
            <Titlebar onToggleSettings={toggleSettings} />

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

            <div class="workspace">
                <main class="main-stage">
                    {#if appStore.activeSection === 'artists'}
                        <ArtistsView />
                    {:else if appStore.activeSection === 'genres'}
                        <GenresView />
                    {:else if appStore.activeSection === 'albums'}
                        <AlbumsView />
                    {:else if appStore.activeSection === 'tracks'}
                        <TracksView />
                    {:else if appStore.activeSection === 'folders'}
                        <FoldersView />
                    {:else if appStore.activeSection === 'playlists'}
                        <PlaylistsView />
                    {:else if appStore.activeSection === 'settings'}
                        <SettingsView onClose={() => appStore.setSection(lastCollectionSection)} />
                    {/if}
                </main>

                <QueueDrawer />
            </div>

            <PlaybackBar mode="collection" />
        </div>
    {/if}
</Tooltip.Provider>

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
        height: 100%;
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
        padding: 7px 16px;
        background: var(--color-danger-soft);
        border-bottom: 1px solid var(--color-danger-border);
        color: var(--color-danger-text);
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
        background: var(--color-danger-hover);
    }
</style>
