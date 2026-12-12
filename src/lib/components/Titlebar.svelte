<script lang="ts">
    import {
        Captions,
        Disc3,
        Folder,
        House,
        Keyboard,
        ListMusic,
        Minimize2,
        Minus,
        Moon,
        MoreVertical,
        Music,
        Play,
        Search,
        Settings,
        Sparkles,
        Square,
        Sun,
        Tag,
        UserRound,
        X,
    } from 'lucide-svelte';
    import { Tooltip } from 'bits-ui';
    import { onDestroy } from 'svelte';
    import { MediaQuery } from 'svelte/reactivity';
    import {
        closeWindow,
        formatCompactTrackArtist,
        formatCompactTrackTitle,
        formatDuration,
        minimizeWindow,
        toggleMaximizeWindow,
    } from '../api';
    import BrandMark from './BrandMark.svelte';
    import CoverArt from './CoverArt.svelte';
    import { isAndroidUA } from '../mobile';
    import { mobileViewport } from '../mobile.svelte';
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

    const compactRail = new MediaQuery('(max-width: 1000px)');

    // One pill glides between nav items instead of the highlight teleporting.
    let navListEl = $state<HTMLElement | null>(null);
    let pillY = $state(0);
    let pillH = $state(0);
    let pillReady = $state(false);

    $effect(() => {
        void appStore.activeSection;
        const nav = navListEl;
        if (!nav) return;
        const update = () => {
            const el = nav.querySelector<HTMLElement>('.nav-item.active');
            if (!el) {
                pillReady = false;
                return;
            }
            const navRect = nav.getBoundingClientRect();
            const itemRect = el.getBoundingClientRect();
            pillY = itemRect.top - navRect.top + nav.scrollTop;
            pillH = itemRect.height;
            pillReady = true;
        };
        update();
        const observer = new ResizeObserver(update);
        observer.observe(nav);
        return () => observer.disconnect();
    });

    // The rail brand comes alive with the music: the C turns into a record.
    let brandPlaying = $derived(appStore.playback.isPlaying && !appStore.playback.isPaused);
    let brandEnergy = $derived.by(() => {
        if (!brandPlaying) return 0;
        const level = appStore.playback.level;
        return Number.isFinite(level) ? Math.max(0, Math.min(1, level * 2.6)) : 0;
    });

    let searchTerm = $derived(appStore.searchQuery.trim());
    let searchArtists = $derived(appStore.filteredArtists.slice(0, 10));
    let searchAlbums = $derived(appStore.filteredAlbums.slice(0, 10));
    let searchTracks = $derived(appStore.filteredTracks.slice(0, 20));
    let topArtist = $derived(searchArtists[0] ?? null);

    $effect(() => {
        if (!appStore.searchOpen || !mobileViewport.current || !searchTerm) return;
        const names = searchArtists.map((a) => a.name);
        if (names.length === 0) return;
        const timer = setTimeout(() => appStore.prefetchArtistPhotos(names), 220);
        return () => clearTimeout(timer);
    });

    function playArtistTop(name: string) {
        const lower = name.toLowerCase();
        const list = appStore.tracks.filter(
            (t) =>
                t.artists.some((a) => a.toLowerCase() === lower) ||
                t.albumArtists.some((a) => a.toLowerCase() === lower),
        );
        closeMobileSearch();
        if (list.length > 0) void appStore.playTracks(list, 0);
    }

    const navGroups = [
        {
            label: 'Explorar',
            items: [
                { id: 'home', label: 'Inicio', icon: House },
                { id: 'highlights', label: 'Destacados', icon: Sparkles },
            ],
        },
        {
            label: 'Tu música',
            items: [
                { id: 'albums', label: 'Álbumes', icon: Disc3 },
                { id: 'artists', label: 'Artistas', icon: UserRound },
                { id: 'tracks', label: 'Canciones', icon: Music },
                { id: 'genres', label: 'Géneros', icon: Tag },
                { id: 'folders', label: 'Carpetas', icon: Folder },
                { id: 'playlists', label: 'Listas', icon: ListMusic },
                { id: 'sync', label: 'Letras', icon: Captions },
            ],
        },
    ] satisfies { label: string; items: { id: NavSection; label: string; icon: unknown }[] }[];

    // searchOpen can be raised from outside the rail (Ctrl/Cmd+K in Now Playing / mini):
    // focus whichever search input is visible once the collection shell remounts.
    $effect(() => {
        if (!appStore.searchOpen) return;
        queueMicrotask(() => {
            if (searchInput && searchInput.getClientRects().length > 0) {
                searchInput.focus();
                searchInput.select();
                // Wide windows use the rail box; there is no overlay to keep open.
                appStore.searchOpen = false;
            } else {
                mobileSearchInput?.focus();
            }
        });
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
        // The tour covers and inerts the shell; its shortcuts must not fire underneath.
        if (appStore.settingsReady && appStore.settings.onboardingVersion === 0) return;
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
            e.preventDefault();
            // The rail search box is hidden at ≤1000px; the overlay bar is the visible input there.
            if (searchInput && searchInput.getClientRects().length > 0) {
                searchInput.focus();
                searchInput.select();
            } else {
                appStore.searchOpen = true;
            }
        }
    }

    onDestroy(() => {
        if (debounceTimer) clearTimeout(debounceTimer);
    });
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- Desktop: a quiet left rail. Mobile: hidden; nav lives at the bottom, search is an overlay. -->
<aside class="rail" aria-label="Biblioteca">
    <div class="brand" data-tauri-drag-region role="img" aria-label="Ciacco">
        <span class="brand-emblem" data-tauri-drag-region>
            <BrandMark size={30} live={brandPlaying} level={brandEnergy} />
        </span>
        <span class="brand-name" data-tauri-drag-region aria-hidden="true">iacco</span>
    </div>

    <!-- Compact widths hide the search box, so the rail keeps a search entry point. -->
    <button
        class="rail-search-btn"
        aria-label="Buscar en la biblioteca"
        title="Buscar (Ctrl+K)"
        onclick={() => (appStore.searchOpen = true)}
    >
        <Search size={18} />
    </button>

    <label class="search-box">
        <Search size={14} class="search-icon" />
        <input
            bind:this={searchInput}
            type="text"
            class="search-input"
            placeholder="Buscar"
            aria-label="Buscar en la biblioteca (Ctrl+K)"
            value={localQuery}
            oninput={(e) => handleSearchInput(e.currentTarget.value)}
        />
        {#if localQuery}
            <button class="clear-btn" aria-label="Borrar búsqueda" onclick={clearSearch}>
                <X size={12} />
            </button>
        {:else if !isAndroidUA}
            <kbd class="search-kbd" aria-hidden="true">Ctrl K</kbd>
        {/if}
    </label>

    <nav class="nav-list" aria-label="Secciones" bind:this={navListEl}>
        <span
            class="nav-pill"
            class:ready={pillReady}
            style:transform="translateY({pillY}px)"
            style:height="{pillH}px"
            aria-hidden="true"
        ></span>
        {#each navGroups as group (group.label)}
            <div class="nav-group">
                <span class="nav-group-label">{group.label}</span>
                {#each group.items as tab (tab.id)}
                    {@const active = appStore.activeSection === tab.id}
                    {@const Icon = tab.icon}
                    <Tooltip.Root disabled={!compactRail.current}>
                        <Tooltip.Trigger
                            class="nav-item {active ? 'active' : ''}"
                            data-nav={tab.id}
                            aria-current={active ? 'page' : undefined}
                            aria-label={tab.label}
                            onclick={() => appStore.setSection(tab.id)}
                        >
                            <span class="nav-ico" aria-hidden="true">
                                <Icon size={18} strokeWidth={active ? 2.2 : 1.8} />
                            </span>
                            <span class="nav-label">{tab.label}</span>
                        </Tooltip.Trigger>
                        <Tooltip.Portal>
                            <Tooltip.Content class="ciacco-tooltip" side="right" sideOffset={10}>
                                {tab.label}
                            </Tooltip.Content>
                        </Tooltip.Portal>
                    </Tooltip.Root>
                {/each}
            </div>
        {/each}
    </nav>

</aside>

{#if !isAndroidUA}
    <!-- Frameless window: a quiet glass island instead of a full-width bar. -->
    <div class="drag-strip" data-tauri-drag-region></div>
    <div class="window-chrome" data-tauri-drag-region>
        <div class="win-tools">
            <button
                class="tool-btn"
                aria-label="Minirreproductor"
                title="Minirreproductor"
                onclick={() => appStore.setMiniPlayerMode(true)}
            >
                <Minimize2 size={14} />
            </button>
            <button
                class="tool-btn"
                aria-label="Atajos de teclado"
                title="Atajos de teclado (?)"
                onclick={() => {
                    appStore.shortcutsModalOpen = true;
                }}
            >
                <Keyboard size={14} />
            </button>
            <button
                class="tool-btn"
                aria-label={appStore.effectiveTheme === 'dark' ? 'Cambiar a tema claro' : 'Cambiar a tema oscuro'}
                title="Tema"
                onclick={() => appStore.toggleTheme()}
            >
                {#key appStore.effectiveTheme}
                    <span class="tool-swap">
                        {#if appStore.effectiveTheme === 'dark'}
                            <Sun size={14} />
                        {:else}
                            <Moon size={14} />
                        {/if}
                    </span>
                {/key}
            </button>
            <button
                class="tool-btn"
                class:active={appStore.activeSection === 'settings'}
                aria-label="Ajustes"
                title="Ajustes"
                onclick={onToggleSettings}
            >
                <Settings size={14} />
            </button>
        </div>
        <span class="chrome-divider" aria-hidden="true"></span>
        <div class="win-controls">
            <button class="win-btn" aria-label="Minimizar" onclick={() => void minimizeWindow()}>
                <Minus size={13} />
            </button>
            <button class="win-btn" aria-label="Maximizar" onclick={() => void toggleMaximizeWindow()}>
                <Square size={10} />
            </button>
            <button class="win-btn close" aria-label="Cerrar" onclick={() => void closeWindow()}>
                <X size={13} />
            </button>
        </div>
    </div>
{/if}

{#if appStore.searchOpen}
    <div class="mobile-search-shell" role="dialog" aria-modal="true" aria-label="Buscar en la biblioteca">
        <div class="mobile-search-bar">
            <div class="m-search-pill">
                <Search size={17} />
                <input
                    bind:this={mobileSearchInput}
                    type="text"
                    class="mobile-search-input"
                    placeholder="Buscar canciones, álbumes, artistas…"
                    aria-label="Buscar en la biblioteca"
                    value={localQuery}
                    oninput={(e) => handleSearchInput(e.currentTarget.value)}
                />
                {#if localQuery}
                    <button
                        class="m-search-clear"
                        aria-label="Limpiar búsqueda"
                        onclick={() => {
                            clearSearch();
                            mobileSearchInput?.focus();
                        }}
                    >
                        <X size={16} />
                    </button>
                {/if}
            </div>
            <button class="m-search-cancel" onclick={closeMobileSearch}>Cancelar</button>
        </div>

        {#if appStore.searchOpen}
            <div class="mobile-search-results">
                {#if !searchTerm}
                    <p class="ms-hint">Escribe para buscar artistas, álbumes o canciones en toda tu biblioteca.</p>
                {:else if searchArtists.length === 0 && searchAlbums.length === 0 && searchTracks.length === 0}
                    <p class="ms-hint">Sin resultados para «{searchTerm}».</p>
                {:else}
                    {#if topArtist}
                        {@const topPhoto = appStore.artistImage(topArtist.name)}
                        <section class="ms-section">
                            <span class="ms-label">Mejor resultado</span>
                            <div
                                class="ms-top-card"
                                role="button"
                                tabindex="0"
                                onclick={() => {
                                    const name = topArtist.name;
                                    closeMobileSearch();
                                    appStore.goToArtist(name);
                                }}
                                onkeydown={(e) => {
                                    if (e.target !== e.currentTarget) return;
                                    if (e.key === 'Enter' || e.key === ' ') {
                                        e.preventDefault();
                                        const name = topArtist.name;
                                        closeMobileSearch();
                                        appStore.goToArtist(name);
                                    }
                                }}
                            >
                                <span class="ms-top-avatar">
                                    {#if topPhoto}
                                        <img src={topPhoto} alt="" />
                                    {:else}
                                        {topArtist.name.charAt(0).toUpperCase()}
                                    {/if}
                                </span>
                                <div class="ms-top-meta">
                                    <div class="ms-top-name truncate">{topArtist.name}</div>
                                    <div class="ms-top-sub tabular-num">
                                        <span>Artista</span>
                                        <span>{topArtist.albumCount} {topArtist.albumCount === 1 ? 'álbum' : 'álbumes'}</span>
                                        <span>{topArtist.trackCount} canciones</span>
                                    </div>
                                </div>
                                <button
                                    class="ms-top-play accent-transition"
                                    aria-label={`Reproducir ${topArtist.name}`}
                                    onclick={(e) => {
                                        e.stopPropagation();
                                        playArtistTop(topArtist.name);
                                    }}
                                >
                                    <Play size={19} fill="currentColor" />
                                </button>
                            </div>
                        </section>
                    {/if}

                    {#if searchArtists.length > 0}
                        <section class="ms-section">
                            <span class="ms-label">Artistas</span>
                            <div class="ms-hscroll">
                                {#each searchArtists as artist (artist.name)}
                                    {@const photo = appStore.artistImage(artist.name)}
                                    <button
                                        class="ms-artist-card"
                                        onclick={() => {
                                            closeMobileSearch();
                                            appStore.goToArtist(artist.name);
                                        }}
                                    >
                                        <span class="ms-artist-avatar">
                                            {#if photo}
                                                <img src={photo} alt="" loading="lazy" />
                                            {:else}
                                                {artist.name.charAt(0).toUpperCase()}
                                            {/if}
                                        </span>
                                        <span class="ms-artist-name truncate">{artist.name}</span>
                                    </button>
                                {/each}
                            </div>
                        </section>
                    {/if}

                    {#if searchAlbums.length > 0}
                        <section class="ms-section">
                            <span class="ms-label">Álbumes</span>
                            <div class="ms-hscroll">
                                {#each searchAlbums as album (album.albumKey)}
                                    <button
                                        class="ms-album-card"
                                        onclick={() => {
                                            closeMobileSearch();
                                            appStore.goToAlbum(album.albumKey);
                                        }}
                                    >
                                        <CoverArt artworkId={album.artworkId} alt={album.title} size={112} rounded="md" />
                                        <span class="ms-album-title truncate">{album.title}</span>
                                        <span class="ms-album-sub truncate">
                                            {album.year > 0 ? album.year : 'Álbum'}
                                        </span>
                                    </button>
                                {/each}
                            </div>
                        </section>
                    {/if}

                    {#if searchTracks.length > 0}
                        <section class="ms-section">
                            <span class="ms-label">Canciones</span>
                            <div class="ms-tracks">
                                {#each searchTracks as track, i (`ms-${track.id}`)}
                                    <div
                                        class="ms-track-row"
                                        role="button"
                                        tabindex="0"
                                        onclick={() => {
                                            const list = appStore.filteredTracks;
                                            closeMobileSearch();
                                            void appStore.playTracks(list, i);
                                        }}
                                        onkeydown={(e) => {
                                            if (e.target !== e.currentTarget) return;
                                            if (e.key === 'Enter' || e.key === ' ') {
                                                e.preventDefault();
                                                const list = appStore.filteredTracks;
                                                closeMobileSearch();
                                                void appStore.playTracks(list, i);
                                            }
                                        }}
                                    >
                                        <CoverArt artworkId={track.artworkId} size={44} rounded="sm" />
                                        <div class="ms-track-meta">
                                            <div class="ms-track-title truncate">
                                                {formatCompactTrackTitle(track.title, track.fileName)}
                                            </div>
                                            <div class="ms-track-sub truncate">
                                                {formatCompactTrackArtist(track)} · {formatDuration(track.durationMs)}
                                            </div>
                                        </div>
                                        <button
                                            class="ms-more-btn"
                                            aria-label="Opciones de la canción"
                                            onclick={(e) => {
                                                e.stopPropagation();
                                                appStore.openTrackContextMenu(e, track, appStore.filteredTracks);
                                            }}
                                        >
                                            <MoreVertical size={18} />
                                        </button>
                                    </div>
                                {/each}
                            </div>
                        </section>
                    {/if}
                {/if}
            </div>
        {/if}
    </div>
{/if}

<style>
    .rail {
        width: 216px;
        flex-shrink: 0;
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding: 0 12px 12px;
        /* True luminous frosted glass driven by theme tokens. */
        background: linear-gradient(180deg, var(--surface-rail) 0%, var(--surface-rail-end) 100%);
        border-right: 1px solid var(--rail-border);
        box-shadow: var(--rail-shadow);
        z-index: 40;
    }

    @media (hover: hover) and (pointer: fine) {
        .rail {
            backdrop-filter: blur(28px) saturate(1.45);
        }
    }

    @media (hover: none) {
        .rail {
            background: color-mix(in oklab, var(--bg-side-pane) 94%, transparent);
        }
    }

    .brand {
        height: 62px;
        display: flex;
        align-items: center;
        gap: 0;
        padding: 4px 10px 0;
        flex-shrink: 0;
    }

    /* The mark is the capital C of the wordmark, with a crisp subtle accent glow. */
    .brand-emblem {
        width: 34px;
        height: 36px;
        flex-shrink: 0;
        display: grid;
        place-items: center;
        color: var(--accent-text);
        filter: drop-shadow(0 0 10px color-mix(in srgb, var(--accent-color) 42%, transparent));
        transition: transform 260ms var(--ease-spring);
    }

    .brand:hover .brand-emblem {
        transform: rotate(-8deg) scale(1.08);
    }

    .brand-name {
        /* The C's arc leaves ~20% air on the right of its box; pull the word back
           so the lockup reads as one word instead of mark + label. */
        margin-left: -4px;
        font-size: 21px;
        font-weight: 800;
        letter-spacing: -0.03em;
        line-height: 1;
        color: var(--text-primary);
    }

    .search-box {
        position: relative;
        display: flex;
        align-items: center;
        height: 36px;
        margin-bottom: 12px;
        border-radius: 999px;
        background: var(--surface-search);
        color: var(--text-muted);
        border: 1px solid var(--search-border);
        box-shadow: var(--search-shadow);
        transition:
            border-color var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart);
    }

    .search-box:hover {
        background: var(--surface-search-hover);
    }

    .search-box:focus-within {
        border-color: var(--accent-ring);
        background: var(--surface-search-hover);
    }

    .search-box :global(.search-icon) {
        position: absolute;
        left: 12px;
        pointer-events: none;
    }

    .search-input {
        width: 100%;
        height: 100%;
        padding: 0 52px 0 34px;
        border: none;
        background: transparent;
        outline: none;
        font-size: 13.5px;
        color: var(--text-primary);
    }

    .search-kbd {
        position: absolute;
        right: 9px;
        padding: 2px 6px;
        border-radius: 5px;
        font-family: var(--font-sans);
        font-size: 10.5px;
        font-weight: 500;
        color: var(--text-muted);
        background: var(--bg-hover);
        border: 1px solid var(--border-subtle);
        pointer-events: none;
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
        position: relative;
        display: flex;
        flex-direction: column;
        gap: 16px;
        min-height: 0;
        overflow-y: auto;
        padding-top: 2px;
        scrollbar-width: none;
    }

    .nav-list::-webkit-scrollbar {
        display: none;
    }

    /* Sliding glassy highlight with subtle accent indicator. */
    .nav-pill {
        position: absolute;
        left: 0;
        right: 0;
        top: 0;
        z-index: 0;
        border-radius: var(--radius-md);
        background: var(--surface-nav-active);
        box-shadow: var(--nav-active-shadow);
        opacity: 0;
        pointer-events: none;
    }

    .nav-pill::before {
        content: '';
        position: absolute;
        left: 4px;
        top: 9px;
        bottom: 9px;
        width: 2.5px;
        border-radius: 999px;
        background: var(--accent-color);
    }

    .nav-pill.ready {
        opacity: 1;
        /* Rows share one height, so only the glide is animated: transform and
           opacity, both compositor-friendly. */
        transition:
            transform 380ms var(--ease-out-quart),
            opacity 160ms ease;
    }

    .nav-group {
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .nav-group-label {
        padding: 0 12px 4px;
        font-size: 12px;
        font-weight: 600;
        color: var(--text-muted);
    }

    /* The item is a Tooltip.Trigger component, so its classes live outside this
       scope; the rail prefix keeps the rules contained. */
    .rail :global(.nav-item) {
        position: relative;
        z-index: 1;
        display: flex;
        align-items: center;
        gap: 12px;
        height: 38px;
        padding: 0 12px;
        border-radius: var(--radius-md);
        font-size: 14px;
        font-weight: 500;
        color: var(--text-secondary);
        text-align: left;
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart),
            transform 180ms var(--ease-spring);
    }

    .rail :global(.nav-item:active) {
        transform: scale(0.97);
    }

    .rail :global(.nav-item:hover) {
        color: var(--text-primary);
        background: color-mix(in srgb, var(--text-primary) 6%, transparent);
    }

    .rail :global(.nav-item.active) {
        color: var(--text-primary);
        font-weight: 600;
    }

    .rail :global(.nav-item.active:hover) {
        background: transparent;
    }

    /* Independent GPU micro-animations per nav icon (zero idle cost). */
    .nav-ico {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        flex-shrink: 0;
        transition:
            transform 340ms var(--ease-spring),
            color var(--dur-fast) var(--ease-out-quart);
        will-change: transform;
    }

    .rail :global(.nav-item.active .nav-ico) {
        color: var(--accent-text);
    }

    .rail :global(.nav-item[data-nav='albums']:hover .nav-ico),
    .rail :global(.nav-item[data-nav='albums'].active .nav-ico) {
        transform: rotate(180deg) scale(1.1);
    }

    .rail :global(.nav-item[data-nav='highlights']:hover .nav-ico),
    .rail :global(.nav-item[data-nav='highlights'].active .nav-ico) {
        transform: rotate(45deg) scale(1.16);
    }

    .rail :global(.nav-item[data-nav='home']:hover .nav-ico),
    .rail :global(.nav-item[data-nav='home'].active .nav-ico) {
        transform: translate3d(0, -2px, 0) scale(1.1);
    }

    .rail :global(.nav-item[data-nav='artists']:hover .nav-ico),
    .rail :global(.nav-item[data-nav='artists'].active .nav-ico) {
        transform: translate3d(0, -1.5px, 0) rotate(-7deg) scale(1.12);
    }

    .rail :global(.nav-item[data-nav='tracks']:hover .nav-ico),
    .rail :global(.nav-item[data-nav='tracks'].active .nav-ico) {
        transform: rotate(-14deg) translate3d(0, -1.5px, 0) scale(1.13);
    }

    .rail :global(.nav-item[data-nav='genres']:hover .nav-ico),
    .rail :global(.nav-item[data-nav='genres'].active .nav-ico) {
        transform: rotate(14deg) scale(1.13);
    }

    .rail :global(.nav-item[data-nav='folders']:hover .nav-ico),
    .rail :global(.nav-item[data-nav='folders'].active .nav-ico) {
        transform: rotate(-8deg) translate3d(1px, -1.5px, 0) scale(1.12);
    }

    .rail :global(.nav-item[data-nav='playlists']:hover .nav-ico),
    .rail :global(.nav-item[data-nav='playlists'].active .nav-ico) {
        transform: translate3d(2.5px, 0, 0) scale(1.11);
    }

    .rail :global(.nav-item[data-nav='sync']:hover .nav-ico),
    .rail :global(.nav-item[data-nav='sync'].active .nav-ico) {
        transform: scale(1.15) translate3d(0, -1px, 0);
    }

    .rail :global(.nav-item.active svg) {
        color: var(--accent-text);
    }

    /* Utilities and caption buttons float directly over the artwork: no capsule,
       no boxes, just the glyphs fused with the top edge. */
    .window-chrome {
        position: fixed;
        top: 5px;
        right: 8px;
        z-index: 45;
        display: flex;
        align-items: center;
        height: 26px;
        padding: 0;
        border: none;
        background: transparent;
        box-shadow: none;
    }

    .win-tools,
    .win-controls {
        display: flex;
        align-items: center;
        gap: 2px;
    }

    .chrome-divider {
        width: 1px;
        height: 12px;
        margin: 0 5px;
        background: color-mix(in srgb, var(--text-primary) 16%, transparent);
    }

    .tool-btn {
        width: 30px;
        height: 22px;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        border-radius: 0;
        background: transparent;
        flex-shrink: 0;
        filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.32));
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            transform 160ms var(--ease-spring);
    }

    .tool-swap {
        display: grid;
        place-items: center;
        animation: tool-swap-in 180ms var(--ease-out-quart) both;
    }

    @keyframes tool-swap-in {
        from {
            opacity: 0;
            transform: rotate(-90deg) scale(0.72);
        }
    }

    .tool-btn:hover {
        color: var(--text-primary);
        transform: scale(1.1);
    }

    .tool-btn:active {
        transform: scale(0.94);
    }

    .tool-btn.active {
        color: var(--accent-text);
    }

    .drag-strip {
        position: fixed;
        top: 0;
        left: 216px;
        right: 250px;
        height: var(--chrome-top);
        z-index: 30;
    }

    .win-btn {
        width: 34px;
        height: 22px;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        border-radius: 0;
        background: transparent;
        filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.32));
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            transform 160ms var(--ease-spring);
    }

    .win-btn:hover {
        color: var(--text-primary);
        transform: scale(1.08);
    }

    .win-btn.close:hover {
        color: var(--color-danger);
    }

    .rail-search-btn {
        display: none;
        width: 44px;
        height: 40px;
        margin: 0 auto;
        place-items: center;
        border-radius: var(--radius-sm);
        color: var(--text-secondary);
        flex-shrink: 0;
    }

    .rail-search-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .mobile-search-shell {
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
        .nav-group-label,
        .search-box {
            display: none;
        }
        .nav-list {
            gap: 10px;
        }
        .rail-search-btn {
            display: grid;
        }
        .rail :global(.nav-item) {
            width: 44px;
            height: 44px;
            justify-content: center;
            padding: 0;
        }
        .drag-strip {
            left: 64px;
        }

        .mobile-search-shell {
            position: fixed;
            inset: 0 0 auto 0;
            z-index: 150;
            display: flex;
            flex-direction: column;
            background: var(--bg-elevated);
            box-shadow: var(--shadow-md);
            animation: dp-sheet-up 180ms var(--ease-out-quart) both;
        }

        .mobile-search-bar {
            display: flex;
            align-items: center;
            gap: 8px;
            padding: calc(var(--safe-top) + 10px) 12px 10px;
            border-bottom: 1px solid var(--border-subtle);
            color: var(--text-muted);
        }

        .m-search-pill {
            flex: 1;
            min-width: 0;
            height: 44px;
            padding: 0 4px 0 14px;
            border-radius: 999px;
            background: var(--bg-input);
            border: 1px solid var(--border-subtle);
            display: flex;
            align-items: center;
            gap: 8px;
        }

        .mobile-search-input {
            flex: 1;
            min-width: 0;
            height: 100%;
            border: none;
            outline: none;
            background: transparent;
            font-size: 15px;
            color: var(--text-primary);
        }

        .m-search-clear {
            width: 44px;
            height: 44px;
            margin-right: -4px;
            border-radius: 50%;
            display: grid;
            place-items: center;
            color: var(--text-secondary);
            flex-shrink: 0;
        }

        .m-search-cancel {
            height: 44px;
            padding: 0 8px;
            font-size: 13.5px;
            font-weight: 600;
            color: var(--text-primary);
            flex-shrink: 0;
        }
    }

    @media (max-width: 768px) {
        .rail,
        .drag-strip,
        .window-chrome {
            display: none;
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .brand:hover .brand-emblem {
            transform: none;
        }
        .nav-pill.ready {
            transition: opacity 160ms ease;
        }
    }

    /* The search overlay opens at 1000px, so its results must render from there too. */
    @media (max-width: 1000px) {
        .mobile-search-shell {
            inset: 0;
            background: var(--bg-primary);
            box-shadow: none;
        }

        .mobile-search-results {
            flex: 1;
            min-height: 0;
            overflow-y: auto;
            padding: 16px 16px calc(24px + var(--safe-bottom));
            display: flex;
            flex-direction: column;
            gap: 24px;
        }

        .ms-hint {
            padding-top: 32px;
            text-align: center;
            font-size: 14px;
            color: var(--text-muted);
        }

        .ms-section {
            display: flex;
            flex-direction: column;
            gap: 10px;
            min-width: 0;
        }

        .ms-label {
            font-size: 12.5px;
            font-weight: 600;
            color: var(--text-muted);
        }

        .ms-top-card {
            display: flex;
            align-items: center;
            gap: 14px;
            padding: 12px;
            border-radius: var(--radius-xl);
            border: 1px solid var(--border-strong);
            background: transparent;
            cursor: pointer;
        }

        .ms-top-avatar {
            width: 58px;
            height: 58px;
            border-radius: 50%;
            overflow: hidden;
            display: grid;
            place-items: center;
            background: var(--bg-active);
            color: var(--text-secondary);
            font-size: 20px;
            font-weight: 600;
            flex-shrink: 0;
        }

        .ms-top-avatar img,
        .ms-artist-avatar img {
            width: 100%;
            height: 100%;
            object-fit: cover;
        }

        .ms-top-meta {
            flex: 1;
            min-width: 0;
        }

        .ms-top-name {
            font-size: 16px;
            font-weight: 700;
            color: var(--text-primary);
        }

        .ms-top-sub {
            display: flex;
            flex-wrap: wrap;
            gap: 2px 8px;
            font-size: 12.5px;
            color: var(--text-secondary);
            margin-top: 2px;
        }

        .ms-top-play {
            width: 48px;
            height: 48px;
            border-radius: 50%;
            display: grid;
            place-items: center;
            background: var(--accent-color);
            color: var(--color-on-accent);
            flex-shrink: 0;
        }

        .ms-hscroll {
            display: flex;
            gap: 14px;
            overflow-x: auto;
            scrollbar-width: none;
            margin-inline: -16px;
            padding-inline: 16px;
        }

        .ms-artist-card {
            width: 80px;
            flex-shrink: 0;
            display: flex;
            flex-direction: column;
            align-items: center;
            gap: 6px;
            text-align: center;
        }

        .ms-artist-avatar {
            width: 68px;
            height: 68px;
            border-radius: 50%;
            overflow: hidden;
            display: grid;
            place-items: center;
            background: var(--bg-active);
            color: var(--text-secondary);
            font-size: 20px;
            font-weight: 600;
        }

        .ms-artist-name {
            width: 100%;
            font-size: 12.5px;
            font-weight: 500;
            color: var(--text-primary);
        }

        .ms-album-card {
            width: 112px;
            flex-shrink: 0;
            display: flex;
            flex-direction: column;
            gap: 4px;
            text-align: left;
        }

        .ms-album-title {
            font-size: 13px;
            font-weight: 600;
            color: var(--text-primary);
            margin-top: 2px;
        }

        .ms-album-sub {
            font-size: 12px;
            color: var(--text-secondary);
        }

        .ms-tracks {
            display: flex;
            flex-direction: column;
            gap: 4px;
        }

        .ms-track-row {
            min-height: 56px;
            padding: 6px 2px 6px 6px;
            border-radius: var(--radius-lg);
            display: flex;
            align-items: center;
            gap: 12px;
            cursor: pointer;
        }

        .ms-track-row:active {
            background: var(--bg-active);
        }

        .ms-track-meta {
            flex: 1;
            min-width: 0;
        }

        .ms-track-title {
            font-size: 14.5px;
            font-weight: 500;
            color: var(--text-primary);
        }

        .ms-track-sub {
            font-size: 12.5px;
            color: var(--text-secondary);
        }

        .ms-more-btn {
            width: 44px;
            height: 44px;
            border-radius: 50%;
            display: grid;
            place-items: center;
            color: var(--text-muted);
            flex-shrink: 0;
        }
    }
</style>
