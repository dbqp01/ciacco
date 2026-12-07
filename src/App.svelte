<script lang="ts">
    import { Tooltip } from 'bits-ui';
    import { onDestroy, onMount } from 'svelte';
    import { resolveArtworkUrl } from './lib/api';
    import BloomCanvas from './lib/components/BloomCanvas.svelte';
    import EqualizerModal from './lib/components/EqualizerModal.svelte';
    import MiniPlayer from './lib/components/MiniPlayer.svelte';
    import MobileBottomNav from './lib/components/MobileBottomNav.svelte';
    import PlaybackBar from './lib/components/PlaybackBar.svelte';
    import QueueDrawer from './lib/components/QueueDrawer.svelte';
    import ShortcutsModal from './lib/components/ShortcutsModal.svelte';
    import Titlebar from './lib/components/Titlebar.svelte';
    import TrackContextMenu from './lib/components/TrackContextMenu.svelte';
    import { isAndroidUA } from './lib/mobile';
    import { appStore } from './lib/stores/app.svelte';
    import type { NavSection } from './lib/types';
    import AlbumsView from './lib/views/AlbumsView.svelte';
    import ArtistsView from './lib/views/ArtistsView.svelte';
    import FoldersView from './lib/views/FoldersView.svelte';
    import GenresView from './lib/views/GenresView.svelte';
    import HighlightsView from './lib/views/HighlightsView.svelte';
    import HomeView from './lib/views/HomeView.svelte';
    import NowPlayingView from './lib/views/NowPlayingView.svelte';
    import PlaylistsView from './lib/views/PlaylistsView.svelte';
    import SettingsView from './lib/views/SettingsView.svelte';
    import TracksView from './lib/views/TracksView.svelte';

    let lastCollectionSection = $state<NavSection>('home');
    let shellArtworkUrl = $derived(resolveArtworkUrl(appStore.playback.currentTrack?.artworkId));

    // Android back: close the top-most overlay, then the mounted view's own detail,
    // then step back to Inicio. Returns false at the root so MainActivity sends the app
    // to the background instead of finishing it.
    function handleBack(): boolean {
        if (appStore.contextMenuTrack) appStore.closeTrackContextMenu();
        else if (appStore.searchOpen) appStore.searchOpen = false;
        else if (appStore.shortcutsModalOpen) appStore.shortcutsModalOpen = false;
        else if (appStore.eqModalOpen) appStore.eqModalOpen = false;
        else if (appStore.queueDrawerOpen) appStore.queueDrawerOpen = false;
        else if (appStore.miniPlayerMode) appStore.setMiniPlayerMode(false);
        // The mounted view closes its detail pane / cover lightbox before any section change.
        else if (appStore.runViewBack()) return true;
        else if (appStore.activeSection === 'now-playing') exitNowPlaying();
        else if (appStore.activeSection === 'settings') appStore.setSection(lastCollectionSection);
        else if (appStore.activeSection !== 'home') appStore.setSection('home');
        else return false;
        return true;
    }

    onMount(() => {
        appStore.setSection('home');
        void appStore.init();
        (window as unknown as { __dpBack?: () => boolean }).__dpBack = handleBack;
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
        void appStore.coverStyle;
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
        const target = e.target as HTMLElement | null;
        const tag = target?.tagName;
        if (
            tag === 'INPUT' ||
            tag === 'TEXTAREA' ||
            tag === 'SELECT' ||
            target?.isContentEditable
        ) {
            return;
        }

        // Titlebar owns Ctrl/Cmd+K while the collection shell is mounted. From Now Playing
        // or the mini player, return to the collection with the search field open.
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
            if (!appStore.miniPlayerMode && appStore.activeSection !== 'now-playing') return;
            e.preventDefault();
            appStore.openLibrarySearch(lastCollectionSection);
            return;
        }

        if (e.key === 'Escape') {
            if (appStore.contextMenuTrack) {
                appStore.closeTrackContextMenu();
            } else if (appStore.shortcutsModalOpen) {
                appStore.shortcutsModalOpen = false;
            } else if (appStore.eqModalOpen) {
                appStore.eqModalOpen = false;
            } else if (appStore.queueDrawerOpen) {
                appStore.queueDrawerOpen = false;
            } else if (appStore.miniPlayerMode) {
                appStore.setMiniPlayerMode(false);
            } else if (appStore.activeSection === 'now-playing') {
                exitNowPlaying();
            } else if (appStore.activeSection === 'settings') {
                appStore.setSection(lastCollectionSection);
            }
            return;
        }

        if (e.code === 'Space' && !e.ctrlKey && !e.metaKey && !e.altKey) {
            // A focused control keeps Space: its own keydown/click owns the key.
            if (
                e.repeat ||
                e.defaultPrevented ||
                target?.closest(
                    'button, [role="button"], [role="slider"], [role="switch"], [role="menuitem"], [role="tab"]',
                )
            ) {
                return;
            }
            e.preventDefault();
            void appStore.togglePlayPause();
            return;
        }

        if ((e.ctrlKey || e.metaKey) && e.key === 'ArrowRight') {
            e.preventDefault();
            void appStore.nextTrack(true);
            return;
        }

        if ((e.ctrlKey || e.metaKey) && e.key === 'ArrowLeft') {
            e.preventDefault();
            void appStore.prevTrack();
            return;
        }

        if (e.shiftKey && !e.ctrlKey && !e.metaKey && e.key === 'ArrowRight') {
            e.preventDefault();
            void appStore.seek(appStore.playback.positionMs + 10_000);
            return;
        }

        if (e.shiftKey && !e.ctrlKey && !e.metaKey && e.key === 'ArrowLeft') {
            e.preventDefault();
            void appStore.seek(appStore.playback.positionMs - 10_000);
            return;
        }

        if (e.key === '?' || (e.shiftKey && e.key === '/')) {
            e.preventDefault();
            appStore.shortcutsModalOpen = !appStore.shortcutsModalOpen;
            return;
        }

        if (e.ctrlKey || e.metaKey || e.altKey) return;

        const lower = e.key.toLowerCase();
        if (lower === 'm') {
            e.preventDefault();
            void appStore.toggleMute();
        } else if (lower === 'l') {
            e.preventDefault();
            appStore.openNowPlaying('lyrics');
        } else if (lower === 'f') {
            e.preventDefault();
            if (appStore.activeSection === 'now-playing') {
                exitNowPlaying();
            } else {
                appStore.openNowPlaying();
            }
        } else if (lower === 'e') {
            e.preventDefault();
            appStore.eqModalOpen = !appStore.eqModalOpen;
        }
    }
</script>

<svelte:window onkeydown={handleGlobalKeydown} />

<Tooltip.Provider delayDuration={150}>
    {#if appStore.miniPlayerMode}
        <MiniPlayer />
    {:else if appStore.activeSection === 'now-playing'}
        <NowPlayingView onBack={exitNowPlaying} />
    {:else}
        <div class="app-shell" class:android-ua={isAndroidUA}>
            <!-- Live GPU-upscaled ambient bloom across the entire shell (behind rail, header & footer). -->
            <BloomCanvas
                artworkSrc={shellArtworkUrl}
                intensity="subtle"
                bloomIntensity={appStore.settings.bloomIntensity ?? 'intense'}
                class="shell-bloom"
            />

            {#if appStore.errorMessage}
                <div class="error-banner" role="alert">
                    <span class="truncate">{appStore.errorMessage}</span>
                    <button
                        class="dismiss-btn"
                        onclick={() => {
                            appStore.errorMessage = null;
                        }}
                    >
                        Cerrar
                    </button>
                </div>
            {/if}

            <div class="workspace">
                <Titlebar onToggleSettings={toggleSettings} />
                <main class="main-stage" class:bleed-top={appStore.activeSection === 'home'}>
                    {#key appStore.activeSection}
                        <div class="stage-view" class:dp-view-enter={!appStore.viewTransitionActive}>
                            {#if appStore.activeSection === 'home'}
                                <HomeView />
                            {:else if appStore.activeSection === 'highlights'}
                                <HighlightsView />
                            {:else if appStore.activeSection === 'artists'}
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
                                <SettingsView
                                    onClose={() => appStore.setSection(lastCollectionSection)}
                                />
                            {/if}
                        </div>
                    {/key}
                </main>

                <QueueDrawer />
            </div>

            <PlaybackBar mode="collection" />
            <MobileBottomNav />
        </div>
    {/if}

    <EqualizerModal />
    <ShortcutsModal />
    <TrackContextMenu />

    {#if appStore.libraryBusy}
        <div class="index-banner" role="status" aria-live="polite">
            <span class="index-spinner" aria-hidden="true"></span>
            <span class="truncate">
                {appStore.statusMessage ??
                    (appStore.isIndexing ? 'Escaneando la biblioteca…' : 'Cargando biblioteca…')}
            </span>
        </div>
    {/if}

    {#if appStore.toastMessage}
        <div class="toast-pill" role="status" aria-live="polite">
            <span>{appStore.toastMessage}</span>
            {#if appStore.toastActionLabel}
                <button class="toast-action" onclick={() => appStore.runToastAction()}>
                    {appStore.toastActionLabel}
                </button>
            {/if}
        </div>
    {/if}
</Tooltip.Provider>

<style>
    .app-shell {
        position: relative;
        isolation: isolate;
        width: 100%;
        max-width: 100%;
        min-width: 0;
        height: 100%;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        overflow-x: clip;
        /* One ambient wash behind every pane; the rail and players sit on it as glass. */
        background:
            radial-gradient(90% 55% at 15% 0%, var(--ambient-soft), transparent 70%),
            radial-gradient(70% 45% at 95% 5%, color-mix(in oklab, var(--ambient-2) 45%, transparent), transparent 70%),
            var(--bg-primary);
        transition: background-color var(--dur-slow) var(--ease-out-quart);
    }

    .app-shell :global(.shell-bloom) {
        z-index: -1;
    }

    .workspace {
        position: relative; /* anchors the queue drawer overlay */
        flex: 1;
        min-height: 0;
        min-width: 0;
        max-width: 100%;
        display: flex;
        overflow: hidden;
        overflow-x: clip;
    }

    .app-shell.android-ua {
        --chrome-top: var(--safe-top);
    }

    /* The canvas breathes the playing cover's colour: a static wash, no blur, no repaint per frame. */
    .main-stage {
        flex: 1;
        min-width: 0;
        max-width: 100%;
        height: 100%;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        overflow-x: clip;
        padding-top: var(--chrome-top);
        background: transparent;
    }

    .main-stage.bleed-top {
        padding-top: 0;
    }

    @media (max-width: 768px) {
        .main-stage,
        .main-stage.bleed-top {
            padding-top: var(--safe-top);
        }
    }

    .stage-view {
        flex: 1;
        min-height: 0;
        min-width: 0;
        height: 100%;
        width: 100%;
        max-width: 100%;
        overflow: hidden;
        overflow-x: clip;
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

    .toast-pill {
        position: fixed;
        left: 50%;
        bottom: calc(var(--footer-height) + 14px);
        transform: translateX(-50%);
        z-index: 260;
        padding: 7px 15px;
        border-radius: 999px;
        background: var(--bg-elevated);
        border: 1px solid var(--border-strong);
        color: var(--text-primary);
        font-size: 12.5px;
        font-weight: 500;
        box-shadow: var(--shadow-md);
        pointer-events: none;
        animation: dp-view-enter 180ms var(--ease-out-quart) both;
        display: inline-flex;
        align-items: center;
        gap: 10px;
    }

    /* Only the undo button is clickable; the pill must not block the UI underneath. */
    .toast-action {
        pointer-events: auto;
        color: var(--accent-text);
        font-weight: 600;
        padding: 2px 4px;
    }

    @media (max-width: 768px) {
        .toast-pill {
            bottom: calc(
                var(--mobile-nav-height) + var(--mobile-mini-bar-height) + var(--safe-bottom) + 12px
            );
            max-width: calc(100vw - 32px);
            text-align: center;
        }
    }

    .index-banner {
        position: fixed;
        top: calc(env(safe-area-inset-top, 0px) + 12px);
        left: 50%;
        transform: translateX(-50%);
        z-index: 260;
        display: flex;
        align-items: center;
        gap: 8px;
        max-width: min(420px, calc(100vw - 32px));
        padding: 7px 14px;
        border-radius: 999px;
        background: var(--bg-elevated);
        border: 1px solid var(--border-strong);
        color: var(--text-secondary);
        font-size: 12.5px;
        box-shadow: var(--shadow-md);
        pointer-events: none;
    }

    .index-spinner {
        width: 12px;
        height: 12px;
        flex-shrink: 0;
        border: 2px solid color-mix(in srgb, var(--accent-color) 26%, transparent);
        border-top-color: var(--accent-color);
        border-radius: 50%;
        animation: index-spin 800ms linear infinite;
    }

    @keyframes index-spin {
        to {
            transform: rotate(360deg);
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .index-spinner {
            animation-duration: 2400ms;
        }
    }
</style>
