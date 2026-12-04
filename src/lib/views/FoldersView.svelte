<script lang="ts">
    import { createVirtualizer } from '@tanstack/svelte-virtual';
    import {
        ArrowLeft,
        ChevronRight,
        CornerLeftUp,
        Folder as FolderIcon,
        FolderOpen,
        FolderPlus,
        Heart,
        MoreVertical,
        Play,
        Shuffle,
        Trash2,
    } from 'lucide-svelte';
    import { untrack } from 'svelte';
    import { formatDuration, formatTrackArtist, pickNativeFolder } from '../api';
    import CoverArt from '../components/CoverArt.svelte';
    import EmptyState from '../components/EmptyState.svelte';
    import FolderPickerModal from '../components/FolderPickerModal.svelte';
    import PlayingBars from '../components/PlayingBars.svelte';
    import { isMobile } from '../mobile';
    import { appStore } from '../stores/app.svelte';
    import type { Folder, Track } from '../types';

    let newFolderPath = $state('');
    let showAddForm = $state(false);
    let pickerOpen = $state(false);
    let currentSubPath = $state('');
    let includeSubfolders = $state(true);
    let mobileTracksOpen = $state(false);

    let folders = $derived(appStore.folders);

    let activeRoot = $derived<Folder | null>(
        appStore.selectedFolderPath
            ? folders.find((f) => f.path === appStore.selectedFolderPath) ?? folders[0] ?? null
            : folders[0] ?? null,
    );

    function normalizePath(p: string): string {
        return p.replace(/\\/g, '/').replace(/\/+$/, '');
    }

    function folderDisplayName(p: string): string {
        const norm = normalizePath(p);
        const idx = norm.lastIndexOf('/');
        return idx >= 0 ? norm.slice(idx + 1) || norm : norm;
    }

    // All tracks under the active root folder
    let rootTracks = $derived.by<Track[]>(() => {
        if (!activeRoot) return [];
        const rootNorm = normalizePath(activeRoot.path).toLowerCase();
        const rootPrefix = rootNorm + '/';
        return appStore.filteredTracks.filter((t) => {
            const norm = normalizePath(t.path).toLowerCase();
            return norm.startsWith(rootPrefix) || norm === rootNorm;
        });
    });

    interface SubfolderEntry {
        name: string;
        relPath: string;
        trackCount: number;
    }

    // Immediate child subdirectories of (activeRoot + currentSubPath)
    let childSubfolders = $derived.by<SubfolderEntry[]>(() => {
        if (!activeRoot) return [];
        const rootNorm = normalizePath(activeRoot.path);
        const baseNorm = currentSubPath ? `${rootNorm}/${currentSubPath}` : rootNorm;
        const baseLower = baseNorm.toLowerCase() + '/';

        const counts = new Map<string, { name: string; relPath: string; count: number }>();

        for (const t of rootTracks) {
            const fullNorm = normalizePath(t.path);
            const fullLower = fullNorm.toLowerCase();
            if (!fullLower.startsWith(baseLower)) continue;

            const remainder = fullNorm.slice(baseNorm.length + 1);
            const slashIdx = remainder.indexOf('/');
            if (slashIdx === -1) continue; // direct file, not inside a subfolder

            const childName = remainder.slice(0, slashIdx);
            const key = childName.toLowerCase();
            const relPath = currentSubPath ? `${currentSubPath}/${childName}` : childName;
            const existing = counts.get(key);
            if (existing) {
                existing.count += 1;
            } else {
                counts.set(key, { name: childName, relPath, count: 1 });
            }
        }

        return Array.from(counts.values())
            .map((v) => ({ name: v.name, relPath: v.relPath, trackCount: v.count }))
            .sort((a, b) => a.name.localeCompare(b.name));
    });

    // Breadcrumb segments inside activeRoot
    let breadcrumbs = $derived.by<{ label: string; relPath: string }[]>(() => {
        if (!activeRoot) return [];
        const crumbs: { label: string; relPath: string }[] = [
            { label: folderDisplayName(activeRoot.path), relPath: '' },
        ];
        if (!currentSubPath) return crumbs;
        const parts = currentSubPath.split('/').filter(Boolean);
        let acc = '';
        for (const part of parts) {
            acc = acc ? `${acc}/${part}` : part;
            crumbs.push({ label: part, relPath: acc });
        }
        return crumbs;
    });

    // A watched root can hold the whole library; render only the visible rows.
    let trackListEl = $state<HTMLDivElement | null>(null);
    const trackRowHeight = () => (isMobile() ? 54 : 46);
    const trackVirtualizer = createVirtualizer<HTMLDivElement, HTMLDivElement>({
        count: 0,
        getScrollElement: () => trackListEl,
        estimateSize: trackRowHeight,
        overscan: 8,
    });
    let lastTrackCount = -1;
    let lastTrackListEl: HTMLDivElement | null = null;

    // Tracks matching the currently browsed folder/subfolder
    let activeTracks = $derived.by<Track[]>(() => {
        if (!activeRoot) return [];
        const rootNorm = normalizePath(activeRoot.path);
        const baseNorm = currentSubPath ? `${rootNorm}/${currentSubPath}` : rootNorm;
        const baseLower = baseNorm.toLowerCase() + '/';

        return rootTracks
            .filter((t) => {
                const fullNorm = normalizePath(t.path);
                const fullLower = fullNorm.toLowerCase();
                if (!fullLower.startsWith(baseLower)) return false;
                if (includeSubfolders) return true;
                const remainder = fullNorm.slice(baseNorm.length + 1);
                return !remainder.includes('/');
            })
            .sort((a, b) => a.path.localeCompare(b.path));
    });

    $effect(() => {
        const count = activeTracks.length;
        const el = trackListEl;
        if (count === lastTrackCount && el === lastTrackListEl) return;
        lastTrackCount = count;
        lastTrackListEl = el;
        untrack(() => {
            $trackVirtualizer.setOptions({ count, estimateSize: trackRowHeight });
            $trackVirtualizer.measure();
        });
    });

    function selectRoot(folder: Folder) {
        appStore.selectedFolderPath = folder.path;
        currentSubPath = '';
        mobileTracksOpen = true;
    }

    function navigateUp() {
        if (!currentSubPath) return;
        const idx = currentSubPath.lastIndexOf('/');
        currentSubPath = idx >= 0 ? currentSubPath.slice(0, idx) : '';
    }

    async function addAndSelectFolder(path: string) {
        const created = await appStore.addMusicFolder(path);
        if (created) {
            appStore.selectedFolderPath = created.path;
            currentSubPath = '';
        }
    }

    async function handleAddFolder(e: Event) {
        e.preventDefault();
        if (!newFolderPath.trim()) return;
        const path = newFolderPath.trim();
        newFolderPath = '';
        showAddForm = false;
        await addAndSelectFolder(path);
    }

    async function handleBrowseFolder() {
        if (!isMobile()) {
            const selected = await pickNativeFolder();
            if (selected !== undefined) {
                if (selected) {
                    await addAndSelectFolder(selected);
                }
                return;
            }
        }
        pickerOpen = true;
    }

    function playShuffled() {
        if (activeTracks.length === 0) return;
        const idx = Math.floor(Math.random() * activeTracks.length);
        if (!appStore.playback.isShuffled) appStore.toggleShuffle();
        void appStore.playTracks(activeTracks, idx);
    }
</script>

<section
    class="folders-split"
    class:mobile-tracks={mobileTracksOpen && Boolean(activeRoot)}
    class:no-folders={folders.length === 0}
>
    <!-- Left pane: Monitored root folders & nested subfolder browser -->
    <aside class="folder-pane">
        <div class="pane-head">
            <div class="head-left">
                <h1 class="pane-title">Carpetas</h1>
                <span class="pane-count">{folders.length}</span>
            </div>
            {#if folders.length > 0}
                <button
                    type="button"
                    class="browse-pill-btn accent-transition"
                    title="Explorar carpetas de música"
                    aria-label="Explorar carpetas de música"
                    onclick={() => void handleBrowseFolder()}
                >
                    <FolderPlus size={14} />
                    <span>Explorar</span>
                </button>
            {/if}
        </div>

        {#if showAddForm}
            <form class="add-form" onsubmit={handleAddFolder}>
                <input
                    type="text"
                    class="path-input"
                    placeholder="/storage/emulated/0/Syncthing/Music"
                    bind:value={newFolderPath}
                />
                <button
                    type="submit"
                    class="add-submit accent-transition"
                    disabled={!newFolderPath.trim()}
                >
                    Agregar
                </button>
            </form>
        {/if}

        {#if folders.length === 0}
            <div class="empty-pane empty-folders">
                <EmptyState
                    title="Todavía no hay carpetas de música"
                    description="Agrega una carpeta para empezar a armar tu biblioteca."
                    onaction={() => void handleBrowseFolder()}
                >
                    {#snippet icon()}
                        <FolderOpen size={34} strokeWidth={1.3} />
                    {/snippet}
                </EmptyState>
                <button
                    type="button"
                    class="manual-link-btn"
                    onclick={() => {
                        showAddForm = !showAddForm;
                    }}
                >
                    {showAddForm ? 'Ocultar ruta manual' : 'O escribe la ruta manualmente'}
                </button>
            </div>
        {:else}
            <!-- Root folders selector strip -->
            <div class="roots-section">
                <div class="section-label">Carpetas vigiladas</div>
                {#each folders as folder (folder.id)}
                    {@const isActive = activeRoot?.id === folder.id}
                    <div
                        class="root-row"
                        class:active={isActive}
                        role="button"
                        tabindex="0"
                        title={folder.path}
                        onclick={() => selectRoot(folder)}
                        onkeydown={(e) => {
                            if (e.key === 'Enter') selectRoot(folder);
                        }}
                    >
                        <FolderOpen size={15} class="folder-glyph" />
                        <span class="truncate root-name">{folderDisplayName(folder.path)}</span>
                        <button
                            class="rm-root-btn"
                            title="Quitar carpeta raíz"
                            aria-label={`Quitar ${folder.path}`}
                            onclick={(e) => {
                                e.stopPropagation();
                                void appStore.removeMusicFolder(folder.id);
                                if (activeRoot?.id === folder.id) {
                                    appStore.selectedFolderPath = null;
                                    currentSubPath = '';
                                }
                            }}
                        >
                            <Trash2 size={13} />
                        </button>
                    </div>
                {/each}
            </div>

            <!-- Nested subfolders inside the selected root -->
            <div class="subfolders-section">
                <div class="section-label">Subcarpetas</div>
                <div class="subfolder-list">
                    {#if currentSubPath}
                        <button class="sub-row up-row" onclick={navigateUp}>
                            <CornerLeftUp size={14} />
                            <span>..</span>
                        </button>
                    {/if}

                    {#if childSubfolders.length === 0}
                        <div class="no-subs">No hay subcarpetas aquí.</div>
                    {:else}
                        {#each childSubfolders as sub (sub.relPath)}
                            <button
                                class="sub-row"
                                onclick={() => {
                                    currentSubPath = sub.relPath;
                                    mobileTracksOpen = true;
                                }}
                            >
                                <FolderIcon size={15} class="folder-glyph" />
                                <span class="truncate sub-name">{sub.name}</span>
                                <span class="sub-count">{sub.trackCount}</span>
                            </button>
                        {/each}
                    {/if}
                </div>
            </div>
        {/if}
    </aside>

    <!-- Right pane: Breadcrumbs + Tracks inside active folder/subfolder -->
    <div class="tracks-pane" class:hidden={!activeRoot}>
        {#if activeRoot}
            <div class="mobile-back-bar">
                <button
                    class="mobile-back-btn"
                    onclick={() => {
                        if (currentSubPath) {
                            navigateUp();
                        } else {
                            mobileTracksOpen = false;
                        }
                    }}
                >
                    <ArrowLeft size={18} />
                    <span>{currentSubPath ? 'Subir' : 'Carpetas'}</span>
                </button>
            </div>

            <div class="tracks-header">
                <nav class="breadcrumbs" aria-label="Ruta de la carpeta">
                    {#each breadcrumbs as crumb, idx (crumb.relPath)}
                        {#if idx > 0}
                            <ChevronRight size={13} class="crumb-sep" />
                        {/if}
                        <button
                            class="crumb-btn"
                            class:current={idx === breadcrumbs.length - 1}
                            onclick={() => {
                                currentSubPath = crumb.relPath;
                            }}
                        >
                            {crumb.label}
                        </button>
                    {/each}
                </nav>

                <div class="tracks-actions">
                    <label class="nested-toggle">
                        <input type="checkbox" bind:checked={includeSubfolders} />
                        <span>Subcarpetas</span>
                    </label>

                    {#if activeTracks.length > 0}
                        <button
                            class="play-btn accent-transition"
                            onclick={() => void appStore.playTracks(activeTracks, 0)}
                        >
                            <Play size={12} fill="currentColor" />
                            <span>Reproducir ({activeTracks.length})</span>
                        </button>
                        <button
                            class="shuffle-icon"
                            title="Reproducir carpeta en aleatorio"
                            aria-label="Reproducir carpeta en aleatorio"
                            onclick={playShuffled}
                        >
                            <Shuffle size={14} />
                        </button>
                    {/if}
                </div>
            </div>

            {#if childSubfolders.length > 0}
                <div class="mobile-subfolders-strip">
                    {#each childSubfolders as sub (sub.relPath)}
                        <button
                            class="mobile-sub-chip"
                            onclick={() => {
                                currentSubPath = sub.relPath;
                            }}
                        >
                            <FolderIcon size={14} />
                            <span class="truncate">{sub.name}</span>
                            <span class="sub-chip-count tabular-num">{sub.trackCount}</span>
                        </button>
                    {/each}
                </div>
            {/if}

            {#if activeTracks.length === 0}
                <div class="empty-pane">
                    No hay canciones en esta carpeta{includeSubfolders ? '' : ' (prueba activar Subcarpetas)'}.
                </div>
            {:else}
                <div bind:this={trackListEl} class="track-list">
                    <div class="virtual-inner" style="height: {$trackVirtualizer.getTotalSize()}px;">
                    {#each $trackVirtualizer.getVirtualItems() as row (row.key)}
                        {@const i = row.index}
                        {@const track = activeTracks[i]}
                        {#if track}
                        {@const isCurrent = appStore.playback.currentTrack?.id === track.id}
                        <div
                            class="track-row"
                            class:current={isCurrent}
                            role="button"
                            tabindex="0"
                            style="height: {row.size - 2}px; transform: translate3d(0, {row.start}px, 0);"
                            onclick={() => void appStore.playTracks(activeTracks, i)}
                            oncontextmenu={(e) =>
                                appStore.openTrackContextMenu(e, track, activeTracks)}
                            onkeydown={(e) => {
                                if (e.key === 'Enter') void appStore.playTracks(activeTracks, i);
                            }}
                        >
                            <span class="t-num">
                                {#if isCurrent}
                                    <PlayingBars
                                        paused={!appStore.playback.isPlaying || appStore.playback.isPaused}
                                    />
                                {:else}
                                    {i + 1}
                                {/if}
                            </span>
                            <CoverArt artworkId={track.artworkId} size={32} rounded="sm" />
                            <div class="t-info">
                                <div class="t-title truncate">{track.title || track.fileName}</div>
                                <div class="t-sub truncate">
                                    {formatTrackArtist(track)}
                                    {#if track.albumTitle}
                                        · {track.albumTitle}
                                    {/if}
                                </div>
                            </div>
                            <button
                                class="love-btn"
                                class:loved={track.love === 1}
                                title={track.love === 1 ? 'Quitar de Me gusta' : 'Me gusta'}
                                aria-label="Alternar Me gusta"
                                onclick={(e) => {
                                    e.stopPropagation();
                                    void appStore.toggleTrackLove(track);
                                }}
                            >
                                <Heart size={13} fill={track.love === 1 ? 'currentColor' : 'none'} />
                            </button>
                            <span class="t-dur">{formatDuration(track.durationMs)}</span>
                            <button
                                class="mobile-more-btn"
                                aria-label="Opciones de la canción"
                                onclick={(e) =>
                                    appStore.openTrackContextMenu(e, track, activeTracks)}
                            >
                                <MoreVertical size={16} />
                            </button>
                        </div>
                        {/if}
                    {/each}
                    </div>
                </div>
            {/if}
        {/if}
    </div>
</section>

<FolderPickerModal
    open={pickerOpen}
    onSelect={(path) => {
        void addAndSelectFolder(path);
    }}
    onClose={() => {
        pickerOpen = false;
    }}
/>

<style>
    .folders-split {
        display: grid;
        grid-template-columns: 290px 1fr;
        height: 100%;
        width: 100%;
        max-width: 100%;
        min-width: 0;
        overflow: hidden;
        overflow-x: clip;
    }

    .folder-pane {
        background: var(--bg-side-pane);
        display: flex;
        flex-direction: column;
        height: 100%;
        min-width: 0;
        max-width: 100%;
        overflow: hidden;
        overflow-x: clip;
    }

    .pane-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 14px 14px 10px 16px;
        flex-shrink: 0;
    }

    .head-left {
        display: flex;
        align-items: baseline;
        gap: 8px;
    }

    .pane-count {
        font-size: 12px;
        font-weight: 500;
        color: var(--text-muted);
    }

    .pane-title {
        font-size: 19px;
        font-weight: 600;
        letter-spacing: -0.018em;
        color: var(--text-primary);
    }

    .browse-pill-btn {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        height: 28px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12px;
        font-weight: 600;
        flex-shrink: 0;
    }

    .browse-pill-btn:hover {
        background: var(--accent-color-hover);
    }

    .empty-folders {
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 12px;
    }

    .manual-link-btn {
        font-size: 12px;
        color: var(--text-muted);
        text-decoration: underline;
        text-underline-offset: 2px;
    }

    .manual-link-btn:hover {
        color: var(--text-primary);
    }

    .add-form {
        display: flex;
        gap: 6px;
        padding: 0 12px 10px;
        flex-shrink: 0;
    }

    .path-input {
        flex: 1;
        min-width: 0;
        height: 30px;
        padding: 0 9px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-primary);
        font-size: 12px;
        outline: none;
    }

    .path-input:focus {
        border-color: var(--accent-text);
    }

    .add-submit {
        padding: 0 11px;
        height: 30px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12px;
        font-weight: 600;
    }

    .section-label {
        font-size: 11.5px;
        font-weight: 600;
        color: var(--text-muted);
        padding: 6px 14px 4px;
    }

    .roots-section {
        display: flex;
        flex-direction: column;
        gap: 2px;
        padding: 0 6px 10px;
        border-bottom: 1px solid var(--border-subtle);
        max-height: 38%;
        overflow-y: auto;
        flex-shrink: 0;
    }

    .root-row {
        display: flex;
        align-items: center;
        gap: 8px;
        padding: 6px 8px;
        border-radius: var(--radius-sm);
        cursor: pointer;
        color: var(--text-secondary);
    }

    .root-row:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .root-row.active {
        background: var(--accent-color-muted);
        color: var(--accent-text);
        font-weight: 600;
    }

    .root-name {
        flex: 1;
        font-size: 13px;
    }

    .rm-root-btn {
        width: 22px;
        height: 22px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        opacity: 0;
    }

    .root-row:hover .rm-root-btn,
    .root-row:focus-within .rm-root-btn {
        opacity: 1;
    }

    .rm-root-btn:hover {
        color: var(--color-danger);
    }

    .subfolders-section {
        flex: 1;
        min-height: 0;
        display: flex;
        flex-direction: column;
        padding-top: 6px;
    }

    .subfolder-list {
        flex: 1;
        overflow-y: auto;
        padding: 0 6px 14px;
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .sub-row {
        width: 100%;
        display: flex;
        align-items: center;
        gap: 8px;
        padding: 6px 8px;
        border-radius: var(--radius-sm);
        font-size: 13px;
        color: var(--text-primary);
        text-align: left;
    }

    .sub-row:hover {
        background: var(--bg-hover);
    }

    .up-row {
        color: var(--accent-text);
        font-weight: 600;
    }

    .sub-name {
        flex: 1;
    }

    .sub-count {
        font-size: 11px;
        color: var(--text-muted);
        font-variant-numeric: tabular-nums;
    }

    .folder-pane :global(.folder-glyph) {
        color: var(--accent-text);
        flex-shrink: 0;
    }

    .no-subs {
        padding: 14px 10px;
        font-size: 12px;
        color: var(--text-muted);
    }

    .folders-split.no-folders {
        grid-template-columns: minmax(0, 1fr);
    }

    .tracks-pane {
        display: flex;
        flex-direction: column;
        height: 100%;
        min-width: 0;
        overflow: hidden;
        background: transparent;
    }

    .tracks-pane.hidden {
        display: none;
    }

    .tracks-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding: 12px 18px;
        border-bottom: 1px solid var(--border-subtle);
        flex-shrink: 0;
    }

    .breadcrumbs {
        display: flex;
        align-items: center;
        flex-wrap: wrap;
        gap: 2px;
        min-width: 0;
    }

    .breadcrumbs :global(.crumb-sep) {
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .crumb-btn {
        padding: 3px 7px;
        border-radius: var(--radius-sm);
        font-size: 13px;
        color: var(--text-secondary);
    }

    .crumb-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .crumb-btn.current {
        color: var(--text-primary);
        font-weight: 600;
    }

    .tracks-actions {
        display: flex;
        align-items: center;
        gap: 10px;
        flex-shrink: 0;
    }

    .nested-toggle {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        font-size: 12px;
        color: var(--text-secondary);
        cursor: pointer;
    }

    .nested-toggle input {
        accent-color: var(--accent-text);
    }

    .play-btn {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 5px 12px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12px;
        font-weight: 600;
    }

    .play-btn:hover {
        background: var(--accent-color-hover);
    }

    .shuffle-icon {
        width: 28px;
        height: 28px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .shuffle-icon:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .track-list {
        flex: 1;
        overflow-y: auto;
        padding: 8px 14px 16px;
    }

    .virtual-inner {
        position: relative;
        width: 100%;
    }

    .track-row {
        position: absolute;
        top: 0;
        left: 0;
        width: 100%;
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 6px 8px;
        margin-bottom: 2px;
        border-radius: var(--radius-sm);
        cursor: pointer;
    }

    .track-row:hover {
        background: var(--bg-hover);
    }

    .track-row.current {
        background: var(--accent-color-subtle);
    }

    .track-row.current .t-title,
    .track-row.current .t-num {
        color: var(--accent-text);
        font-weight: 600;
    }

    .t-num {
        width: 26px;
        text-align: right;
        font-size: 11.5px;
        color: var(--text-muted);
        font-variant-numeric: tabular-nums;
        flex-shrink: 0;
    }

    .t-info {
        flex: 1;
        min-width: 0;
    }

    .t-title {
        font-size: 13px;
        font-weight: 500;
    }

    .t-sub {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .love-btn {
        width: 24px;
        height: 24px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        opacity: 0;
        flex-shrink: 0;
    }

    .track-row:hover .love-btn,
    .track-row:focus-within .love-btn,
    .love-btn.loved {
        opacity: 1;
    }

    .love-btn.loved {
        color: var(--color-love);
    }

    .t-dur {
        font-size: 11.5px;
        color: var(--text-muted);
        font-variant-numeric: tabular-nums;
        flex-shrink: 0;
    }

    .empty-pane {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 12px;
        padding: 28px;
        text-align: center;
        font-size: 12.5px;
        color: var(--text-muted);
    }

    .mobile-back-bar,
    .mobile-subfolders-strip,
    .mobile-more-btn {
        display: none;
    }

    @media (max-width: 768px) {
        .folders-split {
            display: flex;
            flex-direction: column;
        }

        .folders-split:not(.mobile-tracks) .tracks-pane {
            display: none;
        }

        .folders-split.mobile-tracks .folder-pane {
            display: none;
        }

        .folder-pane {
            flex: 1;
            background: var(--bg-primary);
        }

        .path-input,
        .add-submit {
            height: 40px;
            font-size: 14px;
        }

        .browse-pill-btn {
            height: 36px;
            padding: 0 12px;
            font-size: 13px;
        }

        .root-row,
        .sub-row {
            min-height: 48px;
            padding: 8px 10px;
            font-size: 14px;
        }

        .rm-root-btn {
            opacity: 1;
            width: 36px;
            height: 36px;
        }

        .mobile-back-bar {
            display: flex;
            align-items: center;
            padding: 4px 6px;
            background: var(--bg-side-pane);
            border-bottom: 1px solid var(--border-subtle);
            flex-shrink: 0;
        }

        .mobile-back-btn {
            display: inline-flex;
            align-items: center;
            gap: 6px;
            min-height: 44px;
            padding: 0 8px;
            color: var(--accent-text);
            font-size: 14px;
            font-weight: 500;
        }

        .tracks-header {
            flex-wrap: wrap;
            padding: 10px 12px;
            gap: 8px;
        }

        .play-btn {
            min-height: 36px;
        }

        .shuffle-icon {
            width: 38px;
            height: 38px;
        }

        .mobile-subfolders-strip {
            display: flex;
            align-items: center;
            gap: 8px;
            overflow-x: auto;
            padding: 8px 12px;
            border-bottom: 1px solid var(--border-subtle);
            flex-shrink: 0;
        }

        .mobile-sub-chip {
            display: inline-flex;
            align-items: center;
            gap: 6px;
            min-height: 38px;
            padding: 0 12px;
            border-radius: 999px;
            background: var(--bg-side-pane);
            border: 1px solid var(--border-subtle);
            color: var(--text-primary);
            font-size: 12.5px;
            flex-shrink: 0;
            max-width: 200px;
        }

        .sub-chip-count {
            font-size: 11px;
            color: var(--text-muted);
        }

        .track-list {
            padding: 6px 8px 18px;
        }

        .track-row {
            min-height: 52px;
            padding: 6px 4px 6px 8px;
        }

        .t-num,
        .love-btn {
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
    }
</style>
