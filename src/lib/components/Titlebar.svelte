<script lang="ts">
    import { Tooltip } from 'bits-ui';
    import {
        Headphones,
        Keyboard,
        Minimize2,
        Minus,
        Moon,
        Search,
        Settings,
        Square,
        Sun,
        X,
    } from 'lucide-svelte';
    import { onDestroy } from 'svelte';
    import { closeWindow, minimizeWindow, toggleMaximizeWindow } from '../api';
    import { isAndroidUA } from '../mobile';
    import { appStore } from '../stores/app.svelte';
    import type { NavSection } from '../types';

    interface Props {
        onToggleSettings: () => void;
    }

    let { onToggleSettings }: Props = $props();

    let searchInput = $state<HTMLInputElement | null>(null);
    let mobileSearchInput = $state<HTMLInputElement | null>(null);
    let mobileSearchOpen = $state(false);
    let localQuery = $state(appStore.searchQuery);
    let debounceTimer: ReturnType<typeof setTimeout> | null = null;

    const navTabs: { id: NavSection; label: string }[] = [
        { id: 'home', label: 'Home' },
        { id: 'highlights', label: 'Highlights' },
        { id: 'albums', label: 'Albums' },
        { id: 'artists', label: 'Artists' },
        { id: 'tracks', label: 'Tracks' },
        { id: 'genres', label: 'Genres' },
        { id: 'folders', label: 'Folders' },
        { id: 'playlists', label: 'Playlists' },
    ];

    const sectionTitles: Record<NavSection, string> = {
        home: 'Home',
        highlights: 'Highlights',
        artists: 'Artists',
        genres: 'Genres',
        albums: 'Albums',
        tracks: 'Tracks',
        folders: 'Folders',
        playlists: 'Playlists',
        settings: 'Settings',
        'now-playing': 'Now Playing',
    };

    let currentTitle = $derived(sectionTitles[appStore.activeSection] ?? 'Dopamine');

    function openMobileSearch() {
        mobileSearchOpen = true;
        queueMicrotask(() => {
            mobileSearchInput?.focus();
        });
    }

    function closeMobileSearch() {
        clearSearch();
        mobileSearchOpen = false;
    }

    function handleSearchInput(val: string) {
        localQuery = val;
        if (debounceTimer) clearTimeout(debounceTimer);
        debounceTimer = setTimeout(() => {
            appStore.searchQuery = val;
        }, 120);
    }

    function clearSearch() {
        if (debounceTimer) clearTimeout(debounceTimer);
        localQuery = '';
        appStore.searchQuery = '';
    }

    function handleKeydown(e: KeyboardEvent) {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
            e.preventDefault();
            searchInput?.focus();
            searchInput?.select();
        }
    }

    onDestroy(() => {
        if (debounceTimer) clearTimeout(debounceTimer);
    });
</script>

<svelte:window onkeydown={handleKeydown} />

<header class="top-bar" class:android-ua={isAndroidUA} class:mobile-searching={mobileSearchOpen}>
    <!-- Crisp Dopamine headphones mark (no decorative glow) -->
    <div class="brand" data-tauri-drag-region aria-label="Dopamine">
        <Headphones size={17} strokeWidth={2} />
    </div>

    <!-- Mobile section title (hidden on desktop) -->
    <div class="mobile-title truncate">{currentTitle}</div>

    <!-- Mobile expanded collapsible search bar -->
    {#if mobileSearchOpen}
        <div class="mobile-search-bar">
            <Search size={15} class="m-search-icon" />
            <input
                bind:this={mobileSearchInput}
                type="text"
                class="mobile-search-input"
                placeholder="Search library…"
                aria-label="Search library"
                value={localQuery}
                oninput={(e) => handleSearchInput(e.currentTarget.value)}
            />
            <button
                class="m-search-close"
                aria-label="Close search"
                onclick={closeMobileSearch}
            >
                <X size={16} />
            </button>
        </div>
    {/if}

    <!-- Horizontal Dopamine collection tabs -->
    <nav class="nav-tabs" aria-label="Collection sections">
        {#each navTabs as tab (tab.id)}
            <button
                class="nav-tab"
                class:active={appStore.activeSection === tab.id}
                onclick={() => appStore.setSection(tab.id)}
            >
                <span>{tab.label}</span>
            </button>
        {/each}
    </nav>

    <!-- Draggable frameless window area -->
    <div class="drag-spacer" data-tauri-drag-region></div>

    <!-- Right-aligned compact search + quick actions + window controls -->
    <div class="right-cluster">
        <button
            class="mobile-search-trigger"
            class:has-query={localQuery.length > 0}
            aria-label="Search library"
            onclick={openMobileSearch}
        >
            <Search size={18} />
        </button>

        <div class="search-box">
            <Search size={13} class="search-icon" />
            <input
                bind:this={searchInput}
                type="text"
                class="search-input"
                placeholder="Search… (Ctrl+K)"
                aria-label="Search library"
                value={localQuery}
                oninput={(e) => handleSearchInput(e.currentTarget.value)}
            />
            {#if localQuery}
                <button
                    class="clear-btn"
                    aria-label="Clear search"
                    onclick={clearSearch}
                >
                    <X size={12} />
                </button>
            {/if}
        </div>

        {#if !isAndroidUA}
            <Tooltip.Root>
                <Tooltip.Trigger
                    class="tool-btn desktop-only"
                    aria-label="Compact Mini-Player"
                    onclick={() => {
                        appStore.miniPlayerMode = true;
                    }}
                >
                    <Minimize2 size={14} />
                </Tooltip.Trigger>
                <Tooltip.Portal>
                    <Tooltip.Content class="dopamine-tooltip" sideOffset={6}>
                        Mini-Player
                    </Tooltip.Content>
                </Tooltip.Portal>
            </Tooltip.Root>

            <Tooltip.Root>
                <Tooltip.Trigger
                    class="tool-btn desktop-only"
                    aria-label="Keyboard shortcuts"
                    onclick={() => {
                        appStore.shortcutsModalOpen = true;
                    }}
                >
                    <Keyboard size={15} />
                </Tooltip.Trigger>
                <Tooltip.Portal>
                    <Tooltip.Content class="dopamine-tooltip" sideOffset={6}>
                        Keyboard shortcuts (?)
                    </Tooltip.Content>
                </Tooltip.Portal>
            </Tooltip.Root>
        {/if}

        <Tooltip.Root>
            <Tooltip.Trigger
                class="tool-btn"
                aria-label="Toggle theme"
                onclick={() => appStore.toggleTheme()}
            >
                {#if appStore.effectiveTheme === 'dark'}
                    <Sun size={15} />
                {:else}
                    <Moon size={15} />
                {/if}
            </Tooltip.Trigger>
            <Tooltip.Portal>
                <Tooltip.Content class="dopamine-tooltip" sideOffset={6}>
                    {appStore.effectiveTheme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
                </Tooltip.Content>
            </Tooltip.Portal>
        </Tooltip.Root>

        <Tooltip.Root>
            <Tooltip.Trigger
                class="tool-btn {appStore.activeSection === 'settings' ? 'active' : ''}"
                aria-label="Settings"
                onclick={onToggleSettings}
            >
                <Settings size={15} />
            </Tooltip.Trigger>
            <Tooltip.Portal>
                <Tooltip.Content class="dopamine-tooltip" sideOffset={6}>
                    Settings
                </Tooltip.Content>
            </Tooltip.Portal>
        </Tooltip.Root>

        {#if !isAndroidUA}
            <div class="win-controls">
                <button
                    class="win-btn"
                    aria-label="Minimize window"
                    onclick={() => void minimizeWindow()}
                >
                    <Minus size={14} />
                </button>
                <button
                    class="win-btn"
                    aria-label="Maximize window"
                    onclick={() => void toggleMaximizeWindow()}
                >
                    <Square size={11} />
                </button>
                <button
                    class="win-btn close"
                    aria-label="Close window"
                    onclick={() => void closeWindow()}
                >
                    <X size={14} />
                </button>
            </div>
        {/if}
    </div>
</header>

<style>
    .top-bar {
        height: var(--titlebar-height);
        display: flex;
        align-items: stretch;
        background: var(--bg-header);
        flex-shrink: 0;
        z-index: 40;
    }

    .brand {
        width: 46px;
        display: flex;
        align-items: center;
        justify-content: center;
        flex-shrink: 0;
        color: var(--accent-text);
    }

    .nav-tabs {
        display: flex;
        align-items: stretch;
        gap: 0;
        min-width: 0;
        overflow-x: auto;
        scrollbar-width: none;
    }

    .nav-tabs::-webkit-scrollbar {
        display: none;
    }

    .nav-tab {
        position: relative;
        display: flex;
        align-items: center;
        flex-shrink: 0;
        margin: 9px 2px;
        padding: 0 14px;
        border-radius: var(--radius-md);
        font-size: 13.5px;
        font-weight: 400;
        color: var(--text-secondary);
        transition:
            background-color var(--dur-fast) var(--ease-out-quart),
            color var(--dur-fast) var(--ease-out-quart);
    }

    .nav-tab:hover {
        color: var(--text-primary);
        background: var(--bg-hover);
    }

    .nav-tab.active {
        color: var(--text-primary);
        font-weight: 600;
        background: var(--bg-active);
    }

    .drag-spacer {
        flex: 1;
        min-width: 32px;
    }

    .right-cluster {
        display: flex;
        align-items: center;
        gap: 2px;
        flex-shrink: 0;
    }

    .search-box {
        position: relative;
        display: flex;
        align-items: center;
        width: 212px;
        margin-right: 8px;
    }

    .search-box :global(.search-icon) {
        position: absolute;
        left: 10px;
        color: var(--text-muted);
        pointer-events: none;
    }

    .search-input {
        width: 100%;
        height: 28px;
        padding: 0 24px 0 30px;
        border-radius: 999px;
        border: 1px solid var(--field-edge);
        background: var(--bg-input);
        font-size: 12px;
        color: var(--text-primary);
        outline: none;
        transition:
            border-color 150ms var(--ease-out-quart),
            background-color 150ms var(--ease-out-quart);
    }

    .search-input:hover {
        background: var(--bg-elevated);
    }

    .search-input:focus {
        background: var(--bg-elevated);
        border-color: var(--accent-ring);
    }

    .search-input::placeholder {
        color: var(--text-muted);
    }

    .clear-btn {
        position: absolute;
        right: 6px;
        width: 18px;
        height: 18px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }

    .clear-btn:hover {
        background: var(--bg-active);
        color: var(--text-primary);
    }

    .right-cluster :global(.tool-btn) {
        width: 36px;
        height: var(--titlebar-height);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .right-cluster :global(.tool-btn:hover) {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .right-cluster :global(.tool-btn.active) {
        color: var(--accent-text);
    }

    .win-controls {
        display: flex;
        align-items: stretch;
        margin-left: 2px;
    }

    .win-btn {
        width: 46px;
        height: var(--titlebar-height);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .win-btn:hover {
        background: var(--accent-color);
        color: var(--color-on-accent);
    }

    .win-btn.close:hover {
        background: var(--color-danger);
        color: var(--color-on-danger);
    }

    .mobile-title,
    .mobile-search-bar,
    .mobile-search-trigger {
        display: none;
    }

    @media (max-width: 980px) {
        .nav-tab {
            padding: 0 12px;
            font-size: 13px;
        }
        .search-box {
            width: 155px;
        }
    }

    @media (max-width: 768px) {
        .top-bar {
            height: calc(52px + var(--safe-top));
            padding: var(--safe-top) 6px 0 4px;
            align-items: center;
            border-bottom: 1px solid var(--border-subtle);
        }

        .brand {
            width: 40px;
            height: 44px;
        }

        .mobile-title {
            display: block;
            flex: 1;
            min-width: 0;
            font-size: 17px;
            font-weight: 500;
            letter-spacing: -0.015em;
            color: var(--text-primary);
        }

        .nav-tabs,
        .drag-spacer,
        .search-box,
        .win-controls,
        .right-cluster :global(.desktop-only) {
            display: none;
        }

        .mobile-search-trigger {
            display: grid;
            place-items: center;
            width: 44px;
            height: 44px;
            border-radius: var(--radius-md);
            color: var(--text-secondary);
        }

        .mobile-search-trigger.has-query {
            color: var(--accent-text);
        }

        .right-cluster :global(.tool-btn) {
            width: 44px;
            height: 44px;
            border-radius: var(--radius-md);
        }

        .top-bar.mobile-searching .brand,
        .top-bar.mobile-searching .mobile-title,
        .top-bar.mobile-searching .right-cluster {
            display: none;
        }

        .mobile-search-bar {
            display: flex;
            align-items: center;
            gap: 8px;
            flex: 1;
            min-width: 0;
            height: 40px;
            padding: 0 4px 0 12px;
            margin: 0 4px;
            border-radius: 999px;
            background: var(--bg-input);
            border: 1px solid var(--accent-ring);
        }

        .mobile-search-bar :global(.m-search-icon) {
            color: var(--text-muted);
            flex-shrink: 0;
        }

        .mobile-search-input {
            flex: 1;
            min-width: 0;
            height: 100%;
            background: transparent;
            border: none;
            outline: none;
            font-size: 14px;
            color: var(--text-primary);
        }

        .m-search-close {
            width: 36px;
            height: 36px;
            border-radius: 50%;
            display: grid;
            place-items: center;
            color: var(--text-secondary);
            flex-shrink: 0;
        }
    }
</style>
