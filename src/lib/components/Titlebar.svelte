<script lang="ts">
    import {
        Disc3,
        Folder,
        Headphones,
        House,
        Keyboard,
        ListMusic,
        Minimize2,
        Minus,
        Moon,
        Music,
        Search,
        Settings,
        Sparkles,
        Square,
        Sun,
        Tag,
        UserRound,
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
    let localQuery = $state(appStore.searchQuery);
    let debounceTimer: ReturnType<typeof setTimeout> | null = null;

    const navTabs = [
        { id: 'home', label: 'Home', icon: House },
        { id: 'highlights', label: 'Highlights', icon: Sparkles },
        { id: 'albums', label: 'Albums', icon: Disc3 },
        { id: 'artists', label: 'Artists', icon: UserRound },
        { id: 'tracks', label: 'Tracks', icon: Music },
        { id: 'genres', label: 'Genres', icon: Tag },
        { id: 'folders', label: 'Folders', icon: Folder },
        { id: 'playlists', label: 'Playlists', icon: ListMusic },
    ] satisfies { id: NavSection; label: string; icon: unknown }[];

    $effect(() => {
        if (appStore.searchOpen) queueMicrotask(() => mobileSearchInput?.focus());
    });

    function closeMobileSearch() {
        clearSearch();
        appStore.searchOpen = false;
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

<!-- Desktop: a quiet left rail. Mobile: hidden; nav lives at the bottom, search is an overlay. -->
<aside class="rail" aria-label="Library">
    <div class="brand" data-tauri-drag-region>
        <Headphones size={18} strokeWidth={2} />
        <span class="brand-name" data-tauri-drag-region>Dopamine</span>
    </div>

    <label class="search-box">
        <Search size={14} class="search-icon" />
        <input
            bind:this={searchInput}
            type="text"
            class="search-input"
            placeholder="Search"
            aria-label="Search library (Ctrl+K)"
            value={localQuery}
            oninput={(e) => handleSearchInput(e.currentTarget.value)}
        />
        {#if localQuery}
            <button class="clear-btn" aria-label="Clear search" onclick={clearSearch}>
                <X size={12} />
            </button>
        {/if}
    </label>

    <nav class="nav-list" aria-label="Collection sections">
        {#each navTabs as tab (tab.id)}
            {@const active = appStore.activeSection === tab.id}
            {@const Icon = tab.icon}
            <button
                class="nav-item"
                class:active
                aria-current={active ? 'page' : undefined}
                title={tab.label}
                onclick={() => appStore.setSection(tab.id)}
            >
                <Icon size={18} strokeWidth={active ? 2.2 : 1.8} />
                <span class="nav-label">{tab.label}</span>
            </button>
        {/each}
    </nav>

    <div class="rail-foot">
        {#if !isAndroidUA}
            <button
                class="tool-btn"
                aria-label="Mini player"
                title="Mini player"
                onclick={() => {
                    appStore.miniPlayerMode = true;
                }}
            >
                <Minimize2 size={15} />
            </button>
            <button
                class="tool-btn"
                aria-label="Keyboard shortcuts"
                title="Keyboard shortcuts (?)"
                onclick={() => {
                    appStore.shortcutsModalOpen = true;
                }}
            >
                <Keyboard size={15} />
            </button>
        {/if}
        <button
            class="tool-btn"
            aria-label={appStore.effectiveTheme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
            title="Theme"
            onclick={() => appStore.toggleTheme()}
        >
            {#if appStore.effectiveTheme === 'dark'}
                <Sun size={15} />
            {:else}
                <Moon size={15} />
            {/if}
        </button>
        <button
            class="tool-btn"
            class:active={appStore.activeSection === 'settings'}
            aria-label="Settings"
            title="Settings"
            onclick={onToggleSettings}
        >
            <Settings size={15} />
        </button>
    </div>
</aside>

{#if !isAndroidUA}
    <!-- Frameless window: a transparent drag strip and controls, no visible bar -->
    <div class="drag-strip" data-tauri-drag-region></div>
    <div class="win-controls">
        <button class="win-btn" aria-label="Minimize window" onclick={() => void minimizeWindow()}>
            <Minus size={14} />
        </button>
        <button class="win-btn" aria-label="Maximize window" onclick={() => void toggleMaximizeWindow()}>
            <Square size={11} />
        </button>
        <button class="win-btn close" aria-label="Close window" onclick={() => void closeWindow()}>
            <X size={14} />
        </button>
    </div>
{/if}

{#if appStore.searchOpen}
    <div class="mobile-search-bar">
        <Search size={16} />
        <input
            bind:this={mobileSearchInput}
            type="text"
            class="mobile-search-input"
            placeholder="Search library"
            aria-label="Search library"
            value={localQuery}
            oninput={(e) => handleSearchInput(e.currentTarget.value)}
        />
        <button class="m-search-close" aria-label="Close search" onclick={closeMobileSearch}>
            <X size={18} />
        </button>
    </div>
{/if}

<style>
    .rail {
        width: 216px;
        flex-shrink: 0;
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding: 0 10px 12px;
        background: var(--bg-side-pane);
        z-index: 40;
    }

    .brand {
        height: 52px;
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 0 10px;
        color: var(--accent-text);
        flex-shrink: 0;
    }

    .brand-name {
        font-size: 15px;
        font-weight: 600;
        color: var(--text-primary);
    }

    .search-box {
        position: relative;
        display: flex;
        align-items: center;
        height: 36px;
        margin-bottom: 10px;
        border-radius: 999px;
        background: var(--bg-input);
        color: var(--text-muted);
        border: 1px solid transparent;
        transition: border-color var(--dur-fast) var(--ease-out-quart);
    }

    .search-box:focus-within {
        border-color: var(--accent-ring);
    }

    .search-box :global(.search-icon) {
        position: absolute;
        left: 12px;
        pointer-events: none;
    }

    .search-input {
        width: 100%;
        height: 100%;
        padding: 0 30px 0 34px;
        border: none;
        background: transparent;
        outline: none;
        font-size: 13.5px;
        color: var(--text-primary);
    }

    .search-input::placeholder {
        color: var(--text-muted);
    }

    .clear-btn {
        position: absolute;
        right: 6px;
        width: 24px;
        height: 24px;
        display: grid;
        place-items: center;
        border-radius: 999px;
        color: var(--text-secondary);
    }

    .clear-btn:hover {
        background: var(--bg-hover);
    }

    .nav-list {
        display: flex;
        flex-direction: column;
        gap: 2px;
        min-height: 0;
        overflow-y: auto;
    }

    .nav-item {
        display: flex;
        align-items: center;
        gap: 12px;
        height: 38px;
        padding: 0 12px;
        border-radius: var(--radius-md);
        font-size: 14px;
        color: var(--text-secondary);
        text-align: left;
    }

    .nav-item:hover {
        color: var(--text-primary);
        background: var(--bg-hover);
    }

    .nav-item.active {
        color: var(--text-primary);
        font-weight: 600;
        background: var(--accent-soft);
    }

    .nav-item.active :global(svg) {
        color: var(--accent-text);
    }

    .rail-foot {
        margin-top: auto;
        display: flex;
        gap: 2px;
        padding-top: 8px;
    }

    .tool-btn {
        width: 36px;
        height: 36px;
        display: grid;
        place-items: center;
        border-radius: var(--radius-md);
        color: var(--text-secondary);
    }

    .tool-btn:hover {
        color: var(--text-primary);
        background: var(--bg-hover);
    }

    .tool-btn.active {
        color: var(--accent-text);
        background: var(--accent-soft);
    }

    .drag-strip {
        position: fixed;
        top: 0;
        left: 216px;
        right: 138px;
        height: var(--chrome-top);
        z-index: 30;
    }

    .win-controls {
        position: fixed;
        top: 0;
        right: 0;
        display: flex;
        z-index: 45;
    }

    .win-btn {
        width: 46px;
        height: var(--chrome-top);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        border-radius: 0;
    }

    .win-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .win-btn.close:hover {
        background: var(--color-danger);
        color: var(--color-on-danger);
    }

    .mobile-search-bar {
        display: none;
    }

    @media (max-width: 1000px) {
        .rail {
            width: 64px;
            padding: 0 8px 12px;
            align-items: center;
        }
        .brand {
            padding: 0;
            justify-content: center;
        }
        .brand-name,
        .nav-label,
        .search-box {
            display: none;
        }
        .nav-item {
            width: 44px;
            height: 44px;
            justify-content: center;
            padding: 0;
        }
        .rail-foot {
            flex-direction: column;
            align-items: center;
        }
        .drag-strip {
            left: 64px;
        }
    }

    @media (max-width: 768px) {
        .rail,
        .drag-strip,
        .win-controls {
            display: none;
        }

        .mobile-search-bar {
            position: fixed;
            inset: 0 0 auto 0;
            z-index: 120;
            display: flex;
            align-items: center;
            gap: 10px;
            padding: calc(var(--safe-top) + 8px) 8px 8px 16px;
            background: var(--bg-elevated);
            box-shadow: var(--shadow-md);
            color: var(--text-muted);
            animation: dp-sheet-up 180ms var(--ease-out-quart) both;
        }

        .mobile-search-input {
            flex: 1;
            min-width: 0;
            height: 44px;
            border: none;
            outline: none;
            background: transparent;
            font-size: 16px;
            color: var(--text-primary);
        }

        .m-search-close {
            width: 44px;
            height: 44px;
            display: grid;
            place-items: center;
            border-radius: 999px;
            color: var(--text-secondary);
        }
    }
</style>
