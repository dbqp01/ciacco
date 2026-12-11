<script lang="ts">
    import { Disc3, House, Tag, UserRound } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';
    import type { NavSection } from '../types';

    // Four destinations only; the rest (playlists, folders, search, settings) is reached from Inicio.
    const tabs = [
        { id: 'home', label: 'Inicio', icon: House },
        { id: 'albums', label: 'Álbumes', icon: Disc3 },
        { id: 'artists', label: 'Artistas', icon: UserRound },
        { id: 'genres', label: 'Géneros', icon: Tag },
    ] satisfies { id: NavSection; label: string; icon: unknown }[];

    let activeTabIndex = $derived(tabs.findIndex((t) => t.id === appStore.activeSection));
</script>

<nav class="mobile-bottom-nav" aria-label="Navegación principal">
    {#if activeTabIndex >= 0}
        <span class="m-nav-indicator" style="--i:{activeTabIndex}" aria-hidden="true"></span>
    {/if}
    {#each tabs as tab (tab.id)}
        {@const isActive = appStore.activeSection === tab.id}
        {@const Icon = tab.icon}
        <button
            class="m-nav-item"
            class:active={isActive}
            aria-current={isActive ? 'page' : undefined}
            onclick={() => {
                if (isActive) {
                    appStore.runViewBack();
                } else {
                    appStore.setSection(tab.id);
                }
            }}
        >
            <span class="m-nav-icon">
                <Icon size={21} strokeWidth={isActive ? 2.2 : 1.7} />
            </span>
            <span class="m-nav-label">{tab.label}</span>
        </button>
    {/each}
</nav>

<style>
    .mobile-bottom-nav {
        display: none;
    }

    @media (max-width: 768px) {
        .mobile-bottom-nav {
            position: relative;
            display: grid;
            grid-template-columns: repeat(4, minmax(0, 1fr));
            height: calc(var(--mobile-nav-height) + var(--safe-bottom));
            padding-bottom: var(--safe-bottom);
            background: color-mix(in srgb, var(--bg-footer) 72%, transparent);
            border-top: 1px solid var(--border-subtle);
            flex-shrink: 0;
            z-index: 50;
        }

        @media (hover: hover) and (pointer: fine) {
            .mobile-bottom-nav {
                backdrop-filter: blur(18px) saturate(1.15);
            }
        }

        @media (hover: none) {
            .mobile-bottom-nav {
                background: color-mix(in srgb, var(--bg-footer) 94%, transparent);
            }
        }

        /* Same glide as the desktop rail: one capsule travels between tabs. */
        .m-nav-indicator {
            position: absolute;
            top: 6px;
            bottom: calc(var(--safe-bottom) + 6px);
            left: 0;
            width: 25%;
            transform: translateX(calc(var(--i) * 100%));
            transition: transform 380ms var(--ease-out-quart);
            pointer-events: none;
        }

        .m-nav-indicator::after {
            content: '';
            position: absolute;
            inset: 0 8px;
            border-radius: 14px;
            background: var(--accent-soft);
        }

        .m-nav-item {
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            gap: 3px;
            min-height: 48px;
            color: var(--text-muted);
        }

        .m-nav-item.active {
            color: var(--text-primary);
        }

        .m-nav-item.active .m-nav-icon {
            color: var(--accent-text);
        }

        @media (prefers-reduced-motion: reduce) {
            .m-nav-indicator {
                transition: none;
            }
        }

        .m-nav-icon {
            display: grid;
            place-items: center;
            transition: transform var(--dur-fast) var(--ease-out-quart);
        }

        .m-nav-item:active .m-nav-icon {
            transform: scale(0.9);
        }

        .m-nav-label {
            font-size: 11.5px;
            font-weight: 500;
        }

        .m-nav-item.active .m-nav-label {
            font-weight: 600;
        }
    }
</style>
