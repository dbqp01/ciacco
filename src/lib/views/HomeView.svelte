<script lang="ts">
    import {
        AudioLines,
        ChevronLeft,
        ChevronRight,
        Clock,
        Disc3,
        Folder,
        FolderPlus,
        Heart,
        ListMusic,
        MoreVertical,
        Music,
        Pause,
        Play,
        Search,
        Settings,
        Shuffle,
        Sparkles,
    } from 'lucide-svelte';
    import {
        formatCompactTrackArtist,
        formatCompactTrackTitle,
        formatDuration,
        formatTrackArtist,
    } from '../api';
    import BrandMark from '../components/BrandMark.svelte';
    import CoverArt from '../components/CoverArt.svelte';
    import { prefersReducedMotion } from '../mobile';
    import PlayingBars from '../components/PlayingBars.svelte';
    import { appStore } from '../stores/app.svelte';
    import type { Track } from '../types';

    let isPaused = $derived(!appStore.playback.isPlaying || appStore.playback.isPaused);
    let stats = $derived(appStore.libraryStats);

    // Same amplified RMS curve as the player's halo, so card and controls breathe together.
    let leadEnergy = $derived.by(() => {
        if (isPaused) return 0;
        const level = appStore.playback.level;
        return Number.isFinite(level) ? Math.max(0, Math.min(1, level * 2.6)) : 0;
    });

    let hour = $state(new Date().getHours());
    let greeting = $derived(
        hour < 5 ? 'Buenas noches' : hour < 12 ? 'Buenos días' : hour < 18 ? 'Buenas tardes' : 'Buenas noches',
    );

    // Keep the greeting honest across the day boundary while the app stays open.
    $effect(() => {
        const refresh = () => {
            hour = new Date().getHours();
        };
        const id = setInterval(refresh, 60_000);
        document.addEventListener('visibilitychange', refresh);
        return () => {
            clearInterval(id);
            document.removeEventListener('visibilitychange', refresh);
        };
    });

    // Fallback to recently added tracks if no listening history exists yet
    let recentTracks = $derived.by<Track[]>(() => {
        if (appStore.recentlyPlayed.length > 0) return appStore.recentlyPlayed;
        return [...appStore.tracks]
            .sort((a, b) => (b.dateAdded || 0) - (a.dateAdded || 0))
            .slice(0, 14);
    });

    let hasRecentHistory = $derived(appStore.recentlyPlayed.length > 0);
    let lovedTracks = $derived(appStore.lovedTracks);

    let currentTrack = $derived(appStore.playback.currentTrack);
    let leadTrack = $derived(currentTrack ?? recentTracks[0] ?? null);

    // One card per album so a full-album session does not flood a shelf with copies.
    function uniquePerAlbum(list: Track[], excludeAlbum: string | null, limit = 10): Track[] {
        const seen = new Set<string>();
        const out: Track[] = [];
        for (const t of list) {
            if (excludeAlbum && t.albumKey === excludeAlbum) continue;
            const key = t.albumKey || `track:${t.id}`;
            if (seen.has(key)) continue;
            seen.add(key);
            out.push(t);
            if (out.length === limit) break;
        }
        return out;
    }

    let recentShelf = $derived(uniquePerAlbum(recentTracks, leadTrack?.albumKey ?? null));
    let topPlayed = $derived(appStore.mostPlayed.slice(0, 10));
    let leadArtists = $derived(
        leadTrack ? (leadTrack.artists.length > 0 ? leadTrack.artists : leadTrack.albumArtists) : [],
    );

    // Search turns the dashboard into results: artists, albums and songs, each one a way in.
    let searchTerm = $derived(appStore.searchQuery.trim());
    let searchArtists = $derived(appStore.filteredArtists.slice(0, 10));
    let searchAlbums = $derived(appStore.filteredAlbums.slice(0, 8));
    let searchTracks = $derived(appStore.filteredTracks.slice(0, 12));

    function openSearchArtist(name: string) {
        appStore.searchOpen = false;
        appStore.goToArtist(name);
    }

    function openSearchAlbum(albumKey: string) {
        appStore.searchOpen = false;
        appStore.goToAlbum(albumKey);
    }

    function playSearchTrack(index: number) {
        appStore.searchOpen = false;
        void appStore.playTracks(appStore.filteredTracks, index);
    }

    $effect(() => {
        if (!searchTerm) return;
        const names = searchArtists.map((a) => a.name);
        if (names.length === 0) return;
        // Debounced so each keystroke does not restart the prefetch window.
        const timer = setTimeout(() => appStore.prefetchArtistPhotos(names), 250);
        return () => clearTimeout(timer);
    });

    function playFavorites() {
        if (lovedTracks.length === 0) return;
        void appStore.playTracks(lovedTracks, 0);
    }

    function playLead() {
        if (currentTrack) void appStore.togglePlayPause();
        else void appStore.playTracks(recentTracks, 0);
    }

    function scrollRail(e: MouseEvent, dir: -1 | 1) {
        const shelf = (e.currentTarget as HTMLElement).closest('.shelf');
        const rail = shelf?.querySelector<HTMLElement>('.shelf-rail');
        const card = rail?.querySelector<HTMLElement>('.rail-card');
        const gap = rail ? parseFloat(getComputedStyle(rail).columnGap) || 18 : 18;
        const step = card ? (card.offsetWidth + gap) * 2 : 420;
        rail?.scrollBy({ left: dir * step, behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
    }
</script>

{#snippet shelf(title: string, list: Track[], key: string, showCount: boolean)}
    <section class="home-section shelf">
        <div class="section-head">
            <h2>{title}</h2>
            <div class="rail-nav">
                <button class="rail-btn" aria-label="Desplazar a la izquierda" onclick={(e) => scrollRail(e, -1)}>
                    <ChevronLeft size={16} />
                </button>
                <button class="rail-btn" aria-label="Desplazar a la derecha" onclick={(e) => scrollRail(e, 1)}>
                    <ChevronRight size={16} />
                </button>
            </div>
        </div>

        <div class="shelf-rail">
            {#each list as track, i (`${key}-${track.id}-${i}`)}
                {@const isCurrent = currentTrack?.id === track.id}
                <div
                    class="rail-card"
                    class:current={isCurrent}
                    role="button"
                    tabindex="0"
                    onclick={() => void appStore.playTracks(list, i)}
                    oncontextmenu={(e) => appStore.openTrackContextMenu(e, track, list)}
                    onkeydown={(e) => {
                        if (e.target !== e.currentTarget) return;
                        if (e.key === 'Enter' || e.key === ' ') {
                            e.preventDefault();
                            void appStore.playTracks(list, i);
                        }
                    }}
                >
                    <div class="card-cover">
                        <CoverArt artworkId={track.artworkId} alt={track.albumTitle || track.title} rounded="md" />
                        {#if showCount}
                            <span class="play-count-badge tabular-num">{appStore.trackPlayCount(track)}×</span>
                        {/if}
                        <button
                            class="card-play accent-transition"
                            aria-label={`Reproducir ${track.title || track.fileName}`}
                            onclick={(e) => {
                                e.stopPropagation();
                                void appStore.playTracks(list, i);
                            }}
                        >
                            <Play size={16} fill="currentColor" />
                        </button>
                    </div>
                    <div class="card-title truncate">
                        {#if isCurrent}<PlayingBars paused={isPaused} />{/if}
                        <span class="truncate">{formatCompactTrackTitle(track.title, track.fileName)}</span>
                    </div>
                    <div class="card-sub truncate">{formatCompactTrackArtist(track)}</div>
                </div>
            {/each}
        </div>
    </section>
{/snippet}

<section class="home-view">
    <div class="top-wash" aria-hidden="true"></div>
    <div class="home-inner">
        <header class="home-head">
            <div class="head-copy">
                <h1>{greeting}</h1>
                {#if appStore.tracks.length > 0}
                    <p class="library-summary tabular-num">
                        <button onclick={() => appStore.setSection('tracks')}>
                            {stats.trackCount.toLocaleString()} {stats.trackCount === 1 ? 'canción' : 'canciones'}
                        </button>
                        <button onclick={() => appStore.setSection('albums')}>
                            {stats.albumCount.toLocaleString()} {stats.albumCount === 1 ? 'álbum' : 'álbumes'}
                        </button>
                        <button onclick={() => appStore.setSection('artists')}>
                            {stats.artistCount.toLocaleString()} {stats.artistCount === 1 ? 'artista' : 'artistas'}
                        </button>
                        <span>{stats.totalHours} h de música</span>
                    </p>
                {/if}
            </div>
            <div class="head-tools">
                <button class="tool-btn" aria-label="Buscar" onclick={() => (appStore.searchOpen = true)}>
                    <Search size={20} />
                </button>
                <button class="tool-btn" aria-label="Ajustes" onclick={() => appStore.setSection('settings')}>
                    <Settings size={20} />
                </button>
            </div>
        </header>

        {#if !searchTerm}
            <!-- Mobile only: quick monochrome actions + organized Explorar grid -->
            {#if appStore.tracks.length > 0}
                <div class="mobile-quick-actions">
                    <button
                        class="m-act-primary accent-transition"
                        onclick={() => appStore.shufflePlay(appStore.tracks)}
                    >
                        <Shuffle size={16} />
                        <span>Todo aleatorio</span>
                    </button>
                    <button
                        class="m-act-ghost"
                        disabled={lovedTracks.length === 0}
                        onclick={playFavorites}
                    >
                        <Heart size={16} fill={lovedTracks.length > 0 ? 'currentColor' : 'none'} />
                        <span>Me gusta · {lovedTracks.length}</span>
                    </button>
                </div>
            {/if}

            <div class="mobile-explore">
                <span class="mobile-explore-label">Explorar</span>
                <nav class="more-links" aria-label="Más secciones">
                    <button onclick={() => appStore.setSection('tracks')}>
                        <Music size={18} />
                        <span>Canciones</span>
                    </button>
                    <button onclick={() => appStore.setSection('playlists')}>
                        <ListMusic size={18} />
                        <span>Playlists</span>
                    </button>
                    <button onclick={() => appStore.setSection('highlights')}>
                        <Sparkles size={18} />
                        <span>Destacados</span>
                    </button>
                    <button onclick={() => appStore.setSection('folders')}>
                        <Folder size={18} />
                        <span>Carpetas</span>
                    </button>
                </nav>
            </div>
        {/if}

        {#if searchTerm}
            <div class="search-groups">
                {#if searchArtists.length === 0 && searchAlbums.length === 0 && searchTracks.length === 0}
                    <p class="loved-empty">Sin resultados para «{searchTerm}».</p>
                {:else}
                    {#if searchArtists.length > 0}
                        <section class="home-section">
                            <div class="section-head">
                                <h2>Artistas</h2>
                                <span class="result-count tabular-num">{appStore.filteredArtists.length}</span>
                            </div>
                            <div class="artist-chips">
                                {#each searchArtists as artist (artist.name)}
                                    {@const photo = appStore.artistImage(artist.name)}
                                    <button class="artist-chip" onclick={() => openSearchArtist(artist.name)}>
                                        <span class="artist-avatar">
                                            {#if photo}
                                                <img src={photo} alt="" loading="lazy" />
                                            {:else}
                                                {artist.name.charAt(0).toUpperCase()}
                                            {/if}
                                        </span>
                                        <span class="artist-name truncate">{artist.name}</span>
                                    </button>
                                {/each}
                            </div>
                        </section>
                    {/if}

                    {#if searchAlbums.length > 0}
                        <section class="home-section">
                            <div class="section-head">
                                <h2>Álbumes</h2>
                                <span class="result-count tabular-num">{appStore.filteredAlbums.length}</span>
                            </div>
                            <div class="quick-grid">
                                {#each searchAlbums as album (album.albumKey)}
                                    <button class="quick-tile" onclick={() => openSearchAlbum(album.albumKey)}>
                                        <CoverArt
                                            artworkId={album.artworkId}
                                            alt={album.title}
                                            size={56}
                                            rounded="sm"
                                        />
                                        <span class="quick-title">{album.title}</span>
                                    </button>
                                {/each}
                            </div>
                        </section>
                    {/if}

                    {#if searchTracks.length > 0}
                        <section class="home-section">
                            <div class="section-head">
                                <h2>Canciones</h2>
                                <span class="result-count tabular-num">{appStore.filteredTracks.length}</span>
                            </div>
                            <div class="loved-list">
                                {#each searchTracks as track, i (`search-${track.id}`)}
                                    <div
                                        class="loved-row"
                                        role="button"
                                        tabindex="0"
                                        onclick={() => playSearchTrack(i)}
                                        oncontextmenu={(e) =>
                                            appStore.openTrackContextMenu(e, track, appStore.filteredTracks)}
                                        onkeydown={(e) => {
                                            if (e.target !== e.currentTarget) return;
                                            if (e.key === 'Enter' || e.key === ' ') {
                                                e.preventDefault();
                                                playSearchTrack(i);
                                            }
                                        }}
                                    >
                                        <span class="loved-idx tabular-num">{i + 1}</span>
                                        <CoverArt artworkId={track.artworkId} size={40} rounded="sm" />
                                        <div class="loved-meta">
                                            <div class="loved-title truncate">
                                                {track.title || track.fileName}
                                            </div>
                                            <div class="loved-sub">
                                                <span class="truncate">{formatTrackArtist(track)}</span>
                                                {#if track.albumTitle}
                                                    <span class="loved-album truncate">{track.albumTitle}</span>
                                                {/if}
                                            </div>
                                        </div>
                                        <span class="loved-dur tabular-num"
                                            >{formatDuration(track.durationMs)}</span
                                        >
                                    </div>
                                {/each}
                            </div>
                        </section>
                    {/if}
                {/if}
            </div>
        {:else if appStore.tracks.length === 0 && !appStore.libraryBusy}
            <div class="empty-home">
                <div class="empty-copy">
                    <BrandMark size={32} class="empty-brand" />
                    <h2 class="empty-title">Tu música, tu biblioteca</h2>
                    <p class="empty-lede">
                        Indícale a Ciacco las carpetas donde vive tu música. Lee las etiquetas que
                        ya tienes, arma las portadas y guarda la cola donde la dejaste.
                    </p>
                    <button class="btn-primary accent-transition" onclick={() => appStore.setSection('folders')}>
                        <FolderPlus size={16} />
                        <span>Agregar carpeta de música</span>
                    </button>
                </div>

                <ul class="empty-notes">
                    <li>
                        <Clock size={16} />
                        <span>Escuchado recientemente y lo más escuchado, según lo que escuchas</span>
                    </li>
                    <li>
                        <Disc3 size={16} />
                        <span>Portadas leídas de los archivos, no una imagen genérica</span>
                    </li>
                    <li>
                        <AudioLines size={16} />
                        <span>Letra a tiempo y ecualizador de 10 bandas</span>
                    </li>
                </ul>
            </div>
        {:else}
            <!-- Lead: current or last-played track, one tap to resume -->
            <section class="lead" class:paused={isPaused} style="--lead-energy: {leadEnergy.toFixed(3)};">
                <div class="lead-wash" aria-hidden="true"></div>
                {#if leadTrack}
                    <button
                        class="lead-cover"
                        aria-label={currentTrack ? 'Abrir reproducción actual' : `Reproducir ${leadTrack.title || leadTrack.fileName}`}
                        onclick={() => (currentTrack ? appStore.openNowPlaying() : playLead())}
                    >
                        {#key leadTrack.albumKey || leadTrack.id}
                            <div
                                class="cover-crossfade-slot"
                                class:dp-cover-crossfade={!appStore.viewTransitionActive}
                            >
                                <CoverArt
                                    artworkId={leadTrack.artworkId}
                                    alt={leadTrack.albumTitle || leadTrack.title}
                                    rounded="lg"
                                    shadow="lg"
                                />
                            </div>
                        {/key}
                    </button>
                {/if}
                <div class="lead-copy">
                    {#if leadTrack}
                        <p class="lead-overline">{currentTrack ? 'En reproducción' : 'Última reproducción'}</p>
                        <h2 class="lead-title">{leadTrack.title || leadTrack.fileName}</h2>
                        <p class="lead-artist truncate">
                            {#if currentTrack && !isPaused}<PlayingBars paused={false} />{/if}
                            <span class="truncate">
                                {#each leadArtists as name, i (name)}
                                    <button
                                        class="lead-link"
                                        title={`Ir a ${name}`}
                                        onclick={() => appStore.goToArtist(name)}>{name}</button
                                    >{i < leadArtists.length - 1 ? ', ' : ''}
                                {/each}
                                {#if leadArtists.length === 0}{formatTrackArtist(leadTrack)}{/if}
                            </span>
                        </p>
                        {#if leadTrack.albumTitle}
                            <p class="lead-album truncate">
                                <button
                                    class="lead-link"
                                    title="Ir al álbum"
                                    onclick={() => appStore.goToAlbum(leadTrack.albumKey)}
                                    >{leadTrack.albumTitle}</button
                                >
                            </p>
                        {/if}
                    {/if}
                    <div class="lead-actions">
                        {#if leadTrack}
                            <button class="btn-primary accent-transition" onclick={playLead}>
                                {#if currentTrack && !isPaused}
                                    <Pause size={16} fill="currentColor" />
                                    <span>Pausar</span>
                                {:else}
                                    <Play size={16} fill="currentColor" />
                                    <span>{currentTrack ? 'Continuar' : 'Reproducir'}</span>
                                {/if}
                            </button>
                            <button
                                class="lead-love"
                                class:loved={appStore.trackLove(leadTrack) === 1}
                                aria-label={appStore.trackLove(leadTrack) === 1 ? 'Quitar de Me gusta' : 'Me gusta'}
                                onclick={() => void appStore.toggleTrackLove(leadTrack)}
                            >
                                <Heart
                                    size={18}
                                    fill={appStore.trackLove(leadTrack) === 1 ? 'currentColor' : 'none'}
                                />
                            </button>
                        {/if}
                        <button
                            class="btn-ghost"
                            disabled={appStore.tracks.length === 0}
                            onclick={() => appStore.shufflePlay(appStore.tracks)}
                        >
                            <Shuffle size={16} />
                            <span>Todo aleatorio</span>
                        </button>
                        <button class="btn-ghost" disabled={lovedTracks.length === 0} onclick={playFavorites}>
                            <Heart size={15} fill={lovedTracks.length > 0 ? 'currentColor' : 'none'} />
                            <span>Me gusta ({lovedTracks.length})</span>
                        </button>
                    </div>
                </div>
            </section>

            {#if recentShelf.length > 0}
                {@render shelf(hasRecentHistory ? 'Escuchado recientemente' : 'Agregado recientemente', recentShelf, 'recent', false)}
            {/if}

            {#if topPlayed.length > 0}
                <section class="home-section">
                    <div class="section-head">
                        <h2>Lo más escuchado</h2>
                    </div>
                    <div class="loved-list">
                        {#each topPlayed as track, i (`top-${track.id}`)}
                            {@const isCurrent = currentTrack?.id === track.id}
                            <div
                                class="loved-row"
                                class:current={isCurrent}
                                role="button"
                                tabindex="0"
                                onclick={() => void appStore.playTracks(topPlayed, i)}
                                oncontextmenu={(e) => appStore.openTrackContextMenu(e, track, topPlayed)}
                                onkeydown={(e) => {
                                    if (e.target !== e.currentTarget) return;
                                    if (e.key === 'Enter' || e.key === ' ') {
                                        e.preventDefault();
                                        void appStore.playTracks(topPlayed, i);
                                    }
                                }}
                            >
                                <span class="ranking-pos tabular-num" class:top={i < 3}>
                                    {String(i + 1).padStart(2, '0')}
                                </span>
                                <CoverArt artworkId={track.artworkId} size={40} rounded="sm" />
                                <div class="loved-meta">
                                    <div class="loved-title truncate">{track.title || track.fileName}</div>
                                    <div class="loved-sub">
                                        <span class="truncate">{formatTrackArtist(track)}</span>
                                    </div>
                                </div>
                                <span class="ranking-plays tabular-num">{appStore.trackPlayCount(track)}×</span>
                                <button
                                    class="mobile-more-btn"
                                    aria-label="Opciones de la canción"
                                    onclick={(e) => {
                                        e.stopPropagation();
                                        appStore.openTrackContextMenu(e, track, topPlayed);
                                    }}
                                >
                                    <MoreVertical size={18} />
                                </button>
                            </div>
                        {/each}
                    </div>
                </section>
            {/if}

            <!-- Favorites compact quick-play list -->
            <section class="home-section loved-section">
                <div class="section-head">
                    <h2>Me gusta</h2>
                    {#if lovedTracks.length > 0}
                        <button class="section-action" onclick={playFavorites}>
                            <Play size={12} fill="currentColor" />
                            <span>Reproducir todo</span>
                        </button>
                    {/if}
                </div>

                {#if lovedTracks.length === 0}
                    <p class="loved-empty">Toca el corazón en cualquier canción para armar tu lista de Me gusta.</p>
                {:else}
                    <div class="loved-list">
                        {#each lovedTracks.slice(0, 12) as track, i (`loved-${track.id}-${i}`)}
                            {@const isCurrent = currentTrack?.id === track.id}
                            <div
                                class="loved-row"
                                class:current={isCurrent}
                                role="button"
                                tabindex="0"
                                onclick={() => void appStore.playTracks(lovedTracks, i)}
                                oncontextmenu={(e) => appStore.openTrackContextMenu(e, track, lovedTracks)}
                                onkeydown={(e) => {
                                    if (e.target !== e.currentTarget) return;
                                    if (e.key === 'Enter' || e.key === ' ') {
                                        e.preventDefault();
                                        void appStore.playTracks(lovedTracks, i);
                                    }
                                }}
                            >
                                <span class="loved-idx tabular-num">
                                    {#if isCurrent}
                                        <PlayingBars paused={isPaused} />
                                    {:else}
                                        {i + 1}
                                    {/if}
                                </span>
                                <CoverArt artworkId={track.artworkId} size={40} rounded="sm" />
                                <div class="loved-meta">
                                    <div class="loved-title truncate">{track.title || track.fileName}</div>
                                    <div class="loved-sub">
                                        <span class="truncate">{formatTrackArtist(track)}</span>
                                        {#if track.albumTitle}
                                            <span class="loved-album truncate">{track.albumTitle}</span>
                                        {/if}
                                    </div>
                                </div>
                                <button
                                    class="loved-heart"
                                    aria-label="Quitar de Me gusta"
                                    onclick={(e) => {
                                        e.stopPropagation();
                                        void appStore.toggleTrackLove(track);
                                    }}
                                >
                                    <Heart size={14} fill="currentColor" />
                                </button>
                                <span class="loved-dur tabular-num">{formatDuration(track.durationMs)}</span>
                                <button
                                    class="mobile-more-btn"
                                    aria-label="Opciones de la canción"
                                    onclick={(e) => {
                                        e.stopPropagation();
                                        appStore.openTrackContextMenu(e, track, lovedTracks);
                                    }}
                                >
                                    <MoreVertical size={18} />
                                </button>
                            </div>
                        {/each}
                    </div>
                {/if}
            </section>
        {/if}
    </div>
</section>

<style>
    .home-view {
        position: relative;
        height: 100%;
        overflow-y: auto;
        background: transparent;
        padding: calc(var(--chrome-top) + 14px) 32px 40px;
    }

    /* Colour wash that scrolls away with the content */
    .top-wash {
        position: absolute;
        inset: 0 0 auto 0;
        height: 460px;
        pointer-events: none;
        background:
            radial-gradient(80% 100% at 0% 0%, color-mix(in oklab, var(--ambient) 70%, transparent), transparent 70%),
            radial-gradient(60% 80% at 100% 0%, color-mix(in oklab, var(--accent-soft) 80%, transparent), transparent 70%);
    }

    .home-inner {
        position: relative;
        max-width: 1220px;
        min-height: 100%;
        margin: 0 auto;
        display: flex;
        flex-direction: column;
        gap: 32px;
    }

    h1,
    h2 {
        text-wrap: balance;
        overflow-wrap: break-word;
        min-width: 0;
    }

    /* Header */
    .home-head {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: 16px;
    }

    h1 {
        font-size: 32px;
        font-weight: 700;
        letter-spacing: -0.025em;
        line-height: 1.1;
    }

    .library-summary {
        display: flex;
        flex-wrap: wrap;
        gap: 4px 16px;
        margin-top: 6px;
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    .library-summary button {
        padding: 0;
        font: inherit;
        color: inherit;
        text-align: left;
        min-height: 24px;
        border-radius: 2px;
    }

    .library-summary button:hover {
        color: var(--text-primary);
        text-decoration: underline;
        text-underline-offset: 3px;
    }

    .head-tools {
        display: none;
        gap: 4px;
    }

    .tool-btn {
        width: 44px;
        height: 44px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-primary);
        background: color-mix(in oklab, var(--bg-elevated) 60%, transparent);
        transition:
            background-color var(--dur-fast) var(--ease-out-quart),
            transform var(--dur-fast) var(--ease-out-quart);
    }

    .tool-btn:active {
        transform: scale(0.92);
    }

    .mobile-quick-actions,
    .mobile-explore {
        display: none;
    }

    @media (max-width: 768px) {
        .mobile-quick-actions {
            display: grid;
            grid-template-columns: 1fr 1fr;
            gap: 10px;
        }

        .m-act-primary,
        .m-act-ghost {
            height: 48px;
            border-radius: 999px;
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 8px;
            font-size: 13.5px;
            font-weight: 600;
            transition: transform var(--dur-fast) var(--ease-spring), background-color var(--dur-fast) ease;
        }

        .m-act-primary {
            background: var(--accent-color);
            color: var(--color-on-accent);
        }

        .m-act-ghost {
            background: transparent;
            border: 1px solid var(--border-strong);
            color: var(--text-primary);
        }

        .m-act-primary:active:not(:disabled),
        .m-act-ghost:active:not(:disabled) {
            transform: scale(0.95);
        }

        .mobile-explore {
            display: flex;
            flex-direction: column;
            gap: 8px;
        }

        .mobile-explore-label {
            font-size: 11.5px;
            font-weight: 600;
            text-transform: uppercase;
            letter-spacing: 0.08em;
            color: var(--text-muted);
        }

        .mobile-explore {
            order: 9;
        }

        .more-links {
            display: grid;
            grid-template-columns: repeat(4, minmax(0, 1fr));
            gap: 8px;
        }

        .more-links button {
            height: 58px;
            padding: 6px 4px;
            border-radius: 12px;
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            gap: 5px;
            font-size: 11.5px;
            font-weight: 500;
            color: var(--text-secondary);
            background: transparent;
            border: 1px solid var(--border-subtle);
            transition: transform var(--dur-fast) var(--ease-spring), background-color var(--dur-fast) ease;
        }

        .more-links button:active {
            transform: scale(0.95);
            background: var(--bg-active);
            color: var(--text-primary);
        }
    }

    /* Lead block: translucent glass so the live bloom shines through instead of being suffocated */
    .lead {
        position: relative;
        isolation: isolate;
        overflow: hidden;
        display: grid;
        grid-template-columns: 232px minmax(0, 1fr);
        align-items: end;
        gap: 32px;
        padding: 28px;
        border-radius: var(--radius-xl);
        background: color-mix(in oklab, var(--bg-elevated) 46%, transparent);
        border: 1px solid color-mix(in oklab, var(--accent-color) 30%, var(--border-subtle));
        /* The lead card is the player's face on Home: it carries the same live
           accent glow, driven by the current track's energy. */
        box-shadow: 0 calc(16px + var(--lead-energy, 0) * 22px)
            calc(56px + var(--lead-energy, 0) * 64px) -36px
            color-mix(in oklab, var(--accent-color) 70%, transparent);
    }

    @media (hover: hover) and (pointer: fine) {
        .lead {
            backdrop-filter: blur(18px) saturate(1.1);
        }
    }

    .lead-wash {
        position: absolute;
        inset: -35%;
        z-index: -1;
        pointer-events: none;
        opacity: calc(0.45 + var(--lead-energy, 0) * 0.4);
        background:
            radial-gradient(40% 45% at 25% 30%, var(--ambient-2), transparent 70%),
            radial-gradient(35% 40% at 75% 65%, var(--accent-soft), transparent 70%),
            radial-gradient(45% 50% at 20% 80%, color-mix(in oklab, var(--accent-color) 32%, transparent), transparent 70%),
            radial-gradient(30% 35% at 60% 20%, color-mix(in oklab, var(--accent-gradient-end) 22%, transparent), transparent 70%);
        animation: lead-drift 26s ease-in-out infinite alternate;
        will-change: transform;
    }

    /* The wash drifts only while audio plays; idle stays still and cheap. */
    .lead.paused .lead-wash {
        animation-play-state: paused;
    }

    @keyframes lead-drift {
        from {
            transform: translate3d(-6%, -4%, 0) rotate(0deg);
        }
        to {
            transform: translate3d(6%, 5%, 0) rotate(14deg);
        }
    }

    /* Light ground: the accent is dark ink here, so a big glow smears gray.
       The card lifts with a quiet tinted shadow and a near-solid white fill. */
    :global(:root[data-theme='light']) .lead {
        background: color-mix(in oklab, var(--bg-elevated) 88%, transparent);
        border-color: color-mix(in oklab, var(--accent-color) 22%, var(--border-subtle));
        box-shadow: 0 calc(10px + var(--lead-energy, 0) * 12px)
            calc(34px + var(--lead-energy, 0) * 36px) -30px
            color-mix(in oklab, var(--accent-color) 32%, transparent);
    }

    :global(:root[data-theme='light']) .lead-wash {
        opacity: calc(0.5 + var(--lead-energy, 0) * 0.3);
        background:
            radial-gradient(40% 45% at 25% 30%, var(--ambient-2), transparent 70%),
            radial-gradient(35% 40% at 75% 65%, var(--accent-soft), transparent 70%),
            radial-gradient(
                45% 50% at 20% 80%,
                color-mix(in oklab, var(--accent-color) 12%, transparent),
                transparent 70%
            ),
            radial-gradient(
                30% 35% at 60% 20%,
                color-mix(in oklab, var(--accent-gradient-end) 16%, transparent),
                transparent 70%
            );
    }

    .lead-cover {
        display: block;
        width: 100%;
        padding: 0;
        border-radius: var(--cover-radius-lg);
        transition: transform var(--dur-med) var(--ease-out-quart);
    }

    .lead-cover:hover {
        transform: scale(1.02);
    }

    .lead-copy {
        min-width: 0;
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding-bottom: 4px;
    }

    .lead-overline {
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 0.08em;
        text-transform: uppercase;
        color: var(--text-muted);
    }

    .lead-link {
        font: inherit;
        color: inherit;
        padding: 0;
        max-width: 100%;
        text-align: inherit;
    }

    .lead-link:hover {
        color: var(--accent-text);
        text-decoration: underline;
        text-underline-offset: 3px;
    }

    .lead-love {
        width: 44px;
        height: 44px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        flex-shrink: 0;
        color: var(--text-secondary);
        border: 1px solid var(--border-strong);
        background: color-mix(in oklab, var(--bg-primary) 30%, transparent);
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            border-color var(--dur-fast) var(--ease-out-quart),
            transform var(--dur-fast) var(--ease-out-quart);
    }

    .lead-love:hover {
        color: var(--color-love);
        border-color: var(--accent-ring);
    }

    .lead-love:active {
        transform: scale(0.92);
    }

    .lead-love.loved {
        color: var(--color-love);
        border-color: color-mix(in oklab, var(--color-love) 45%, transparent);
    }

    .lead-title {
        font-size: clamp(30px, 4vw, 44px);
        font-weight: 800;
        letter-spacing: -0.03em;
        line-height: 1.02;
        color: var(--text-primary);
        display: -webkit-box;
        -webkit-line-clamp: 2;
        line-clamp: 2;
        -webkit-box-orient: vertical;
        overflow: hidden;
    }

    .lead-artist {
        display: flex;
        align-items: center;
        gap: 8px;
        margin-top: 4px;
        font-size: 17px;
        font-weight: 500;
        color: var(--text-primary);
    }

    .lead-album {
        font-size: 15px;
        color: var(--text-secondary);
    }

    .lead-actions {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 10px;
        margin-top: 18px;
    }

    .btn-primary,
    .btn-ghost {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 8px;
        min-height: 44px;
        padding: 0 22px;
        border-radius: 999px;
        font-size: 15px;
        font-weight: 600;
        white-space: nowrap;
        transition:
            transform var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart),
            border-color var(--dur-fast) var(--ease-out-quart),
            color var(--dur-fast) var(--ease-out-quart);
    }

    .btn-primary {
        background: var(--accent-color);
        color: var(--color-on-accent);
        padding: 0 28px;
    }

    .btn-primary:hover:not(:disabled) {
        background: var(--accent-color-hover);
        transform: scale(1.03);
    }

    .btn-ghost {
        background: color-mix(in oklab, var(--bg-primary) 30%, transparent);
        border: 1px solid var(--border-strong);
        color: var(--text-primary);
        font-weight: 500;
    }

    .btn-ghost:hover:not(:disabled) {
        border-color: var(--accent-ring);
        color: var(--accent-text);
    }

    .btn-primary:active:not(:disabled),
    .btn-ghost:active:not(:disabled) {
        transform: scale(0.96);
    }

    /* Quick picks */
    .quick-grid {
        display: grid;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        gap: 10px;
        margin-top: -12px;
    }

    .quick-tile {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
        padding: 0 12px 0 0;
        border-radius: var(--radius-md);
        overflow: hidden;
        text-align: left;
        background: color-mix(in oklab, var(--bg-elevated) 70%, transparent);
        transition:
            background-color var(--dur-fast) var(--ease-out-quart),
            transform var(--dur-fast) var(--ease-out-quart);
    }

    .quick-tile :global(.cover-art) {
        flex-shrink: 0;
        border-radius: 0;
    }

    .quick-tile:hover {
        background: var(--bg-hover);
    }

    .quick-tile:active {
        transform: scale(0.98);
    }

    .quick-title {
        flex: 1;
        min-width: 0;
        font-size: 13.5px;
        font-weight: 600;
        line-height: 1.25;
        color: var(--text-primary);
        display: -webkit-box;
        -webkit-line-clamp: 2;
        line-clamp: 2;
        -webkit-box-orient: vertical;
        overflow: hidden;
    }

    /* Search results: the dashboard turns into a way to reach what was typed */
    .search-groups {
        display: flex;
        flex-direction: column;
        gap: 28px;
    }

    .result-count {
        font-size: 12.5px;
        color: var(--text-muted);
    }

    .artist-chips {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
    }

    .artist-chip {
        display: flex;
        align-items: center;
        gap: 10px;
        max-width: 240px;
        height: 56px;
        padding: 0 16px 0 6px;
        border-radius: 999px;
        border: 1px solid var(--border-subtle);
        background: color-mix(in oklab, var(--bg-elevated) 60%, transparent);
        transition: background-color var(--dur-fast) var(--ease-out-quart);
    }

    .artist-chip:hover {
        background: var(--bg-hover);
    }

    .artist-avatar {
        width: 44px;
        height: 44px;
        border-radius: 50%;
        overflow: hidden;
        display: grid;
        place-items: center;
        flex-shrink: 0;
        background: var(--bg-active);
        color: var(--text-secondary);
        font-size: 16px;
        font-weight: 600;
    }

    .artist-avatar img {
        width: 100%;
        height: 100%;
        object-fit: cover;
    }

    .artist-name {
        font-size: 14px;
        font-weight: 600;
    }

    /* Sections and shelves */
    .home-section {
        display: flex;
        flex-direction: column;
        gap: 12px;
        min-width: 0;
    }

    .section-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
    }

    h2 {
        font-size: 20px;
        font-weight: 700;
        letter-spacing: -0.015em;
    }

    .section-action {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        min-height: 32px;
        padding: 0 14px;
        border-radius: 999px;
        background: var(--accent-soft);
        color: var(--accent-text);
        font-size: 13.5px;
        font-weight: 500;
    }

    .section-action:hover {
        background: var(--accent-color-muted);
    }

    .rail-nav {
        display: flex;
        gap: 6px;
    }

    @media (hover: hover) and (pointer: fine) {
        .rail-nav {
            opacity: 0;
            transition: opacity var(--dur-fast) var(--ease-out-quart);
        }

        .shelf:hover .rail-nav,
        .shelf:focus-within .rail-nav {
            opacity: 1;
        }
    }

    .rail-btn {
        width: 32px;
        height: 32px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        background: var(--bg-elevated);
        color: var(--text-secondary);
    }

    .rail-btn:hover {
        color: var(--text-primary);
        background: var(--bg-hover);
    }

    .shelf-rail {
        display: flex;
        gap: 18px;
        overflow-x: auto;
        padding: 2px 2px 10px;
        scroll-padding-inline: 2px;
        scrollbar-width: none;
    }

    .shelf-rail::-webkit-scrollbar {
        display: none;
    }

    .rail-card {
        flex: 0 0 176px;
        width: 176px;
        display: flex;
        flex-direction: column;
        gap: 4px;
        cursor: pointer;
        scroll-snap-align: start;
    }

    .card-cover {
        position: relative;
        width: 100%;
        margin-bottom: 6px;
        border-radius: var(--cover-radius-md);
        transition: transform var(--dur-med) var(--ease-out-quart);
    }

    .rail-card:hover .card-cover {
        transform: translateY(-3px);
    }

    /* Ring as a fading overlay so the highlight arrives and leaves, never snaps. */
    .rail-card.current .card-cover::after {
        content: '';
        position: absolute;
        inset: 0;
        border-radius: inherit;
        box-shadow: inset 0 0 0 2px var(--accent-color);
        opacity: 0;
        pointer-events: none;
        transition: opacity var(--dur-fast) var(--ease-out-quart);
    }

    .rail-card.current .card-cover::after {
        opacity: 1;
    }

    .play-count-badge {
        position: absolute;
        left: 8px;
        top: 8px;
        padding: 2px 8px;
        border-radius: 999px;
        font-size: 12px;
        font-weight: 600;
        background: color-mix(in oklab, var(--bg-primary) 80%, transparent);
        color: var(--text-primary);
    }

    .card-play {
        position: absolute;
        right: 10px;
        bottom: 10px;
        width: 44px;
        height: 44px;
        border-radius: 50%;
        background: var(--accent-color);
        color: var(--color-on-accent);
        display: grid;
        place-items: center;
        box-shadow: var(--shadow-md);
        opacity: 0;
        transform: translateY(6px);
        transition:
            opacity var(--dur-fast) var(--ease-out-quart),
            transform var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart);
    }

    .rail-card:hover .card-play,
    .rail-card:focus-visible .card-play,
    .card-play:focus-visible {
        opacity: 1;
        transform: none;
    }

    .card-play:hover {
        background: var(--accent-color-hover);
        transform: scale(1.06);
    }

    .card-title {
        display: flex;
        align-items: center;
        gap: 6px;
        font-size: 15px;
        font-weight: 600;
        color: var(--text-primary);
    }

    .rail-card.current .card-title {
        color: var(--accent-text);
    }

    .card-sub {
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    /* Favorites */
    .loved-section {
        padding: 16px 18px 10px;
        border: 1px solid var(--border-subtle);
        border-radius: var(--radius-xl);
        background: color-mix(in oklab, var(--bg-elevated) 42%, transparent);
    }

    .loved-list {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(100%, 340px), 1fr));
        gap: 2px 16px;
    }

    .loved-row {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
        padding: 6px 8px;
        border-radius: var(--radius-sm);
        cursor: pointer;
        transition: background-color var(--dur-fast) var(--ease-out-quart);
    }

    .loved-row:hover {
        background: var(--bg-hover);
    }

    .loved-row.current {
        background: var(--accent-soft);
    }

    .loved-row.current .loved-title {
        color: var(--accent-text);
    }

    .loved-idx {
        width: 22px;
        display: inline-flex;
        justify-content: flex-end;
        font-size: 12px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .ranking-pos {
        width: 28px;
        font-size: 15px;
        font-weight: 600;
        color: var(--text-muted);
        text-align: right;
        flex-shrink: 0;
    }

    .ranking-pos.top {
        color: var(--accent-text);
    }

    .ranking-plays {
        font-size: 12px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .loved-meta {
        flex: 1;
        min-width: 0;
    }

    .loved-title {
        font-size: 13.5px;
        font-weight: 600;
    }

    .loved-sub {
        display: flex;
        gap: 12px;
        min-width: 0;
        font-size: 12px;
        color: var(--text-secondary);
    }

    .loved-album {
        color: var(--text-muted);
    }

    .loved-heart {
        width: 32px;
        height: 32px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-muted);
        flex-shrink: 0;
        opacity: 0;
        transition:
            opacity var(--dur-fast) ease,
            color var(--dur-fast) ease;
    }

    .loved-row:hover .loved-heart,
    .loved-row:focus-within .loved-heart,
    .loved-heart:focus-visible {
        opacity: 1;
    }

    .loved-heart:hover {
        color: var(--color-love);
        background: var(--bg-active);
    }

    @media (hover: none) {
        .loved-heart {
            opacity: 1;
        }
    }

    .loved-dur {
        font-size: 12px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .loved-empty {
        padding: 18px 20px;
        border-radius: var(--radius-md);
        background: color-mix(in oklab, var(--bg-elevated) 60%, transparent);
        color: var(--text-secondary);
        font-size: 13.5px;
    }

    /* Empty library */
    .empty-home {
        flex: 1;
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 56px;
        padding: 24px;
        flex-wrap: wrap;
    }

    .empty-copy {
        max-width: 430px;
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 14px;
    }

    .empty-copy :global(.empty-brand) {
        color: var(--text-primary);
    }

    .empty-title {
        font-size: 32px;
        font-weight: 700;
        letter-spacing: -0.025em;
        line-height: 1.12;
    }

    .empty-lede {
        font-size: 15px;
        line-height: 1.55;
        color: var(--text-secondary);
        text-wrap: pretty;
    }

    .empty-notes {
        list-style: none;
        display: flex;
        flex-direction: column;
        gap: 2px;
        max-width: 360px;
        border-radius: var(--radius-lg);
        background: color-mix(in oklab, var(--bg-elevated) 60%, transparent);
        padding: 6px;
    }

    .empty-notes li {
        display: flex;
        align-items: center;
        gap: 12px;
        padding: 12px 14px;
        font-size: 13.5px;
        line-height: 1.4;
        color: var(--text-secondary);
    }

    .empty-notes :global(svg) {
        flex-shrink: 0;
        color: var(--accent-text);
    }

    .mobile-more-btn {
        display: none;
    }

    @media (max-width: 1080px) {
        .quick-grid {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
    }

    @media (hover: none) {
        .card-play {
            display: none;
        }
    }

    @media (max-width: 1000px) {
        .head-tools {
            display: flex;
            flex-shrink: 0;
        }
    }

    @media (max-width: 768px) {
        .home-view {
            padding: 12px 16px 28px;
            overflow-x: clip;
            max-width: 100%;
        }

        .top-wash {
            height: 520px;
            background:
                linear-gradient(180deg, var(--ambient) 0%, color-mix(in oklab, var(--ambient) 40%, transparent) 55%, transparent 100%),
                radial-gradient(70% 50% at 100% 0%, var(--accent-soft), transparent 70%);
        }

        .home-inner {
            gap: 24px;
            min-width: 0;
            max-width: 100%;
        }

        .home-head {
            align-items: center;
        }

        h1 {
            font-size: 28px;
        }

        .section-action {
            min-height: 44px;
            padding: 0 16px;
        }

        .library-summary {
            display: none;
        }

        /* Phone: the lead card keeps the player's face on the page, scaled down. */
        .lead {
            grid-template-columns: 84px minmax(0, 1fr);
            align-items: center;
            gap: 14px;
            padding: 12px;
            border-radius: var(--radius-lg);
        }

        .lead-copy {
            gap: 2px;
            padding-bottom: 0;
        }

        .lead-overline {
            font-size: 10px;
        }

        .lead-title {
            font-size: 21px;
            -webkit-line-clamp: 1;
            line-clamp: 1;
        }

        .lead-artist {
            margin-top: 0;
            font-size: 13.5px;
            gap: 6px;
        }

        .lead-album,
        .lead-actions .btn-ghost {
            display: none;
        }

        .lead-actions {
            margin-top: 8px;
            gap: 8px;
        }

        .lead-actions .btn-primary {
            min-height: 36px;
            padding: 0 14px;
            font-size: 13px;
        }

        .lead-love {
            width: 36px;
            height: 36px;
        }

        .lead-cover:hover {
            transform: none;
        }

        .quick-grid {
            gap: 8px;
            margin-top: -8px;
        }

        .rail-nav {
            display: none;
        }

        .shelf-rail {
            gap: 12px;
            margin-inline: -16px;
            padding-inline: 16px;
            scroll-padding-inline: 16px;
            scroll-snap-type: x mandatory;
            scrollbar-width: none;
        }

        .rail-card {
            flex: 0 0 148px;
            width: 148px;
        }

        .card-title {
            font-size: 13.5px;
        }

        .card-sub {
            font-size: 12px;
        }

        .loved-section {
            padding: 0;
            border: 0;
            background: none;
        }

        .loved-row {
            min-height: 56px;
            padding: 6px;
        }

        .loved-idx,
        .loved-heart {
            display: none;
        }

        .mobile-more-btn {
            display: grid;
            place-items: center;
            width: 44px;
            height: 44px;
            border-radius: 50%;
            color: var(--text-muted);
            flex-shrink: 0;
        }

        .empty-home {
            flex-direction: column;
            align-items: flex-start;
            gap: 24px;
            padding: 8px 0;
        }

        .empty-copy :global(.empty-brand) {
        color: var(--text-primary);
    }

    .empty-title {
            font-size: 24px;
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .lead-wash {
            animation: none;
        }
    }
</style>
