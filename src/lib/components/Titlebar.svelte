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
    import { appStore } from '../stores/app.svelte';
    import type { NavSection } from '../types';

    interface Props {
        onToggleSettings: () => void;
    }

    let { onToggleSettings }: Props = $props();

    let searchInput = $state<HTMLInputElement | null>(null);
    let localQuery = $state(appStore.searchQuery);
    let debounceTimer: ReturnType<typeof setTimeout> | null = null;

    const navTabs: { id: NavSection; label: string }[] = [
        { id: 'home', label: 'Home' },
        { id: 'artists', label: 'Artists' },
        { id: 'genres', label: 'Genres' },
        { id: 'albums', label: 'Albums' },
        { id: 'tracks', label: 'Tracks' },
        { id: 'folders', label: 'Folders' },
        { id: 'playlists', label: 'Playlists' },
    ];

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

<header class="top-bar">
    <!-- Crisp Dopamine headphones mark (no decorative glow) -->
    <div class="brand" data-tauri-drag-region aria-label="Dopamine">
        <Headphones size={17} strokeWidth={2} />
    </div>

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

        <Tooltip.Root>
            <Tooltip.Trigger
                class="tool-btn"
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
                class="tool-btn"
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
        color: var(--accent-color);
    }

    .nav-tabs {
        display: flex;
        align-items: stretch;
        gap: 0;
    }

    .nav-tab {
        position: relative;
        display: flex;
        align-items: center;
        padding: 0 20px;
        font-size: 13.5px;
        font-weight: 400;
        letter-spacing: 0.005em;
        color: var(--text-muted);
        border-bottom: 2px solid transparent;
    }

    .nav-tab:hover {
        color: var(--text-primary);
        background: var(--bg-hover);
    }

    .nav-tab.active {
        color: var(--text-primary);
        font-weight: 500;
        border-bottom-color: var(--accent-color);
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
        border: 1px solid transparent;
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
        color: var(--accent-color);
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

    @media (max-width: 980px) {
        .nav-tab {
            padding: 0 12px;
            font-size: 13px;
        }
        .search-box {
            width: 155px;
        }
    }
</style>
