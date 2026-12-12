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
            /* Opaque by default: touch devices would re-run a 24 px blur over the
               animating bloom every frame (see PlaybackBar for the same trade). */
            background: color-mix(in srgb, var(--bg-footer) 94%, transparent);
            border-top: 1px solid color-mix(in srgb, var(--text-primary) 9%, transparent);
            box-shadow: inset 0 1px 0 color-mix(in srgb, var(--text-primary) 7%, transparent);
            flex-shrink: 0;
            z-index: 50;
        }

        @media (hover: hover) and (pointer: fine) {
            .mobile-bottom-nav {
                background: color-mix(in oklab, var(--bg-footer) 58%, transparent);
                backdrop-filter: blur(24px) saturate(1.3);
                -webkit-backdrop-filter: blur(24px) saturate(1.3);
            }

            :global(:root[data-theme='light']) .mobile-bottom-nav {
                background: color-mix(in oklab, var(--bg-footer) 76%, transparent);
            }
        }

        :global(:root[data-lite='true']) .mobile-bottom-nav {
            backdrop-filter: none;
            -webkit-backdrop-filter: none;
            background: color-mix(in oklab, var(--bg-footer) 96%, transparent);
        }

        /* Same glide as the desktop rail: one glassy capsule travels between tabs on GPU. */
        .m-nav-indicator {
            position: absolute;
            top: 6px;
            bottom: calc(var(--safe-bottom) + 6px);
            left: 0;
            width: 25%;
            transform: translate3d(calc(var(--i) * 100%), 0, 0);
            transition: transform 340ms var(--ease-out-quart);
            pointer-events: none;
        }

        .m-nav-indicator::after {
            content: '';
            position: absolute;
            inset: 0 8px;
            border-radius: 14px;
            background: color-mix(in oklab, var(--accent-soft) 95%, transparent);
            border: 1px solid color-mix(in oklab, var(--accent-color) 24%, transparent);
            box-shadow: inset 0 1px 0 color-mix(in srgb, var(--text-primary) 10%, transparent);
        }

        :global(:root[data-theme='light']) .m-nav-indicator::after {
            box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.72);
        }

        .m-nav-item {
            position: relative;
            z-index: 1;
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            gap: 3px;
            min-height: 48px;
            color: var(--text-muted);
            transition: color var(--dur-fast) var(--ease-out-quart);
        }

        .m-nav-item.active {
            color: var(--text-primary);
        }

        .m-nav-icon {
            display: grid;
            place-items: center;
            transition:
                transform 240ms var(--ease-spring),
                color var(--dur-fast) var(--ease-out-quart);
        }

        .m-nav-item.active .m-nav-icon {
            color: var(--accent-text);
            transform: translate3d(0, -1px, 0);
            animation: m-nav-pop 280ms var(--ease-spring) both;
        }

        .m-nav-item:active .m-nav-icon {
            transform: scale(0.86);
        }

        .m-nav-label {
            font-size: 11.5px;
            font-weight: 500;
            transition: opacity var(--dur-fast) var(--ease-out-quart);
        }

        .m-nav-item.active .m-nav-label {
            font-weight: 600;
        }

        .m-nav-item:active .m-nav-label {
            opacity: 0.78;
        }

        @keyframes m-nav-pop {
            0% {
                transform: translate3d(0, 1px, 0) scale(0.88);
            }
            65% {
                transform: translate3d(0, -2px, 0) scale(1.1);
            }
            100% {
                transform: translate3d(0, -1px, 0) scale(1);
            }
        }

        @media (prefers-reduced-motion: reduce) {
            .m-nav-indicator,
            .m-nav-icon,
            .m-nav-label {
                transition: none;
            }

            .m-nav-item.active .m-nav-icon {
                animation: none;
                transform: none;
            }

            .m-nav-item:active .m-nav-icon {
                transform: none;
            }
        }
    }
</style>
