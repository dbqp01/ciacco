<script lang="ts">
    import { DropdownMenu } from 'bits-ui';
    import {
        Check,
        Disc3,
        Folder,
        Home,
        Library,
        ListMusic,
        Music,
        Search,
        Settings,
        Sparkles,
        Tag,
        UserRound,
    } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';
    import type { NavSection } from '../types';

    const primaryTabs: { id: NavSection; label: string }[] = [
        { id: 'home', label: 'Home' },
        { id: 'albums', label: 'Albums' },
        { id: 'artists', label: 'Artists' },
        { id: 'tracks', label: 'Tracks' },
    ];

    const moreTabs: { id: NavSection; label: string }[] = [
        { id: 'highlights', label: 'Highlights' },
        { id: 'playlists', label: 'Playlists' },
        { id: 'folders', label: 'Folders' },
        { id: 'genres', label: 'Genres' },
    ];

    let moreActive = $derived(
        appStore.activeSection === 'highlights' ||
            appStore.activeSection === 'playlists' ||
            appStore.activeSection === 'folders' ||
            appStore.activeSection === 'genres' ||
            appStore.activeSection === 'settings',
    );

    let moreLabel = $derived.by(() => {
        if (appStore.activeSection === 'highlights') return 'Highlights';
        if (appStore.activeSection === 'playlists') return 'Playlists';
        if (appStore.activeSection === 'folders') return 'Folders';
        if (appStore.activeSection === 'genres') return 'Genres';
        if (appStore.activeSection === 'settings') return 'Settings';
        return 'Library';
    });

    // Sliding underline: one indicator, moved by the active tab's grid column.
    let activeTabIndex = $derived.by(() => {
        const idx = primaryTabs.findIndex((t) => t.id === appStore.activeSection);
        if (idx >= 0) return idx;
        return moreActive ? primaryTabs.length : -1;
    });
</script>

<nav class="mobile-bottom-nav" aria-label="Primary navigation">
    {#if activeTabIndex >= 0}
        <span class="m-nav-indicator" style="--i:{activeTabIndex}" aria-hidden="true"></span>
    {/if}
    {#each primaryTabs as tab (tab.id)}
        {@const isActive = appStore.activeSection === tab.id}
        <button
            class="m-nav-item"
            class:active={isActive}
            aria-current={isActive ? 'page' : undefined}
            onclick={() => appStore.setSection(tab.id)}
        >
            <span class="m-nav-icon">
                {#if tab.id === 'home'}
                    <Home size={20} strokeWidth={isActive ? 2.2 : 1.75} />
                {:else if tab.id === 'albums'}
                    <Disc3 size={20} strokeWidth={isActive ? 2.2 : 1.75} />
                {:else if tab.id === 'artists'}
                    <UserRound size={20} strokeWidth={isActive ? 2.2 : 1.75} />
                {:else}
                    <Music size={20} strokeWidth={isActive ? 2.2 : 1.75} />
                {/if}
            </span>
            <span class="m-nav-label">{tab.label}</span>
        </button>
    {/each}

    <DropdownMenu.Root>
        <DropdownMenu.Trigger
            class="m-nav-item {moreActive ? 'active' : ''}"
            aria-label="More: search, playlists, folders, genres, settings"
        >
            <span class="m-nav-icon">
                {#if appStore.activeSection === 'highlights'}
                    <Sparkles size={20} strokeWidth={2.2} />
                {:else if appStore.activeSection === 'playlists'}
                    <ListMusic size={20} strokeWidth={2.2} />
                {:else if appStore.activeSection === 'folders'}
                    <Folder size={20} strokeWidth={2.2} />
                {:else if appStore.activeSection === 'genres'}
                    <Tag size={20} strokeWidth={2.2} />
                {:else if appStore.activeSection === 'settings'}
                    <Settings size={20} strokeWidth={2.2} />
                {:else}
                    <Library size={20} strokeWidth={1.75} />
                {/if}
            </span>
            <span class="m-nav-label">{moreLabel}</span>
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
            <DropdownMenu.Content
                class="dopamine-menu-content mobile-more-menu"
                side="top"
                sideOffset={10}
                align="end"
            >
                <DropdownMenu.Item
                    class="dopamine-menu-item"
                    onSelect={() => {
                        appStore.searchOpen = true;
                    }}
                >
                    <span class="more-item-left"><Search size={16} /><span>Search</span></span>
                </DropdownMenu.Item>
                {#each moreTabs as item (item.id)}
                    {@const active = appStore.activeSection === item.id}
                    <DropdownMenu.Item
                        class="dopamine-menu-item"
                        onSelect={() => appStore.setSection(item.id)}
                    >
                        <span class="more-item-left">
                            {#if item.id === 'highlights'}
                                <Sparkles size={16} />
                            {:else if item.id === 'playlists'}
                                <ListMusic size={16} />
                            {:else if item.id === 'folders'}
                                <Folder size={16} />
                            {:else}
                                <Tag size={16} />
                            {/if}
                            <span>{item.label}</span>
                        </span>
                        {#if active}
                            <Check size={15} />
                        {/if}
                    </DropdownMenu.Item>
                {/each}
                <DropdownMenu.Item
                    class="dopamine-menu-item"
                    onSelect={() => appStore.setSection('settings')}
                >
                    <span class="more-item-left"><Settings size={16} /><span>Settings</span></span>
                    {#if appStore.activeSection === 'settings'}
                        <Check size={15} />
                    {/if}
                </DropdownMenu.Item>
            </DropdownMenu.Content>
        </DropdownMenu.Portal>
    </DropdownMenu.Root>
</nav>

<style>
    .mobile-bottom-nav {
        display: none;
    }

    @media (max-width: 768px) {
        .mobile-bottom-nav {
            display: grid;
            grid-template-columns: repeat(5, 1fr);
            align-items: stretch;
            min-height: calc(var(--mobile-nav-height) + var(--safe-bottom));
            padding-bottom: var(--safe-bottom);
            background: var(--bg-header);
            border-top: 1px solid var(--border-subtle);
            flex-shrink: 0;
            z-index: 45;
            position: relative;
        }

        .m-nav-indicator {
            position: absolute;
            left: 0;
            bottom: calc(var(--safe-bottom) + 3px);
            width: 20%;
            display: flex;
            justify-content: center;
            pointer-events: none;
            transition: transform 440ms var(--spring);
            transform: translateX(calc(var(--i, 0) * 100%));
        }

        .m-nav-indicator::after {
            content: '';
            width: 18px;
            height: 2px;
            border-radius: 2px;
            background: var(--accent-color);
        }

        .mobile-bottom-nav :global(.m-nav-item) {
            min-height: 52px;
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            gap: 3px;
            padding: 6px 2px;
            color: var(--text-muted);
            position: relative;
        }

        .mobile-bottom-nav :global(.m-nav-item.active) {
            color: var(--accent-text);
        }

        .m-nav-icon {
            display: grid;
            place-items: center;
            width: 32px;
            height: 24px;
            border-radius: 999px;
            transition:
                background-color 160ms var(--ease-out-quart),
                transform 320ms var(--spring);
        }

        .mobile-bottom-nav :global(.m-nav-item:active .m-nav-icon) {
            transform: scale(0.86);
        }

        .mobile-bottom-nav :global(.m-nav-item.active .m-nav-icon) {
            background: var(--accent-soft);
            transform: translateY(-1px) scale(1.05);
        }

        .m-nav-label {
            font-size: 11px;
            font-weight: 500;
            letter-spacing: 0.01em;
            line-height: 1;
            white-space: nowrap;
            transition: transform 320ms var(--spring);
        }

        .mobile-bottom-nav :global(.m-nav-item.active .m-nav-label) {
            transform: translateY(-1px);
        }
    }

    :global(.mobile-more-menu) {
        min-width: 184px;
    }

    .more-item-left {
        display: inline-flex;
        align-items: center;
        gap: 10px;
    }
</style>
