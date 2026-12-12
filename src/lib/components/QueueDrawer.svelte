<script lang="ts">
    import { createVirtualizer } from '@tanstack/svelte-virtual';
    import { ChevronDown, ChevronUp, GripVertical, ListPlus, Trash2, X } from 'lucide-svelte';
    import { onDestroy, tick, untrack } from 'svelte';
    import { fade, fly } from 'svelte/transition';
    import { formatDuration, formatTrackArtist } from '../api';
    import { isMobile } from '../mobile';
    import { mobileViewport } from '../mobile.svelte';
    import { appStore } from '../stores/app.svelte';
    import CoverArt from './CoverArt.svelte';
    import PlayingBars from './PlayingBars.svelte';

    let savingPlaylist = $state(false);
    let playlistName = $state('');
    let isPaused = $derived(!appStore.playback.isPlaying || appStore.playback.isPaused);
    let drawerEl = $state<HTMLElement | null>(null);
    let isMobileDrawer = $derived(mobileViewport.current);

    // A moved queue row glows once so the arrival is legible at a glance.
    let arrivedIndex = $state<number | null>(null);
    let arrivedTimer: ReturnType<typeof setTimeout> | null = null;

    function cueArrival(index: number) {
        arrivedIndex = index;
        if (arrivedTimer) clearTimeout(arrivedTimer);
        arrivedTimer = setTimeout(() => {
            arrivedIndex = null;
            arrivedTimer = null;
        }, 240);
    }

    onDestroy(() => {
        if (arrivedTimer) clearTimeout(arrivedTimer);
    });

    $effect(() => {
        if (!appStore.queueDrawerOpen || !isMobileDrawer) return;
        const previous =
            document.activeElement instanceof HTMLElement ? document.activeElement : null;
        void tick().then(() => drawerEl?.focus());
        return () => {
            previous?.focus?.();
        };
    });

    function handleDrawerKeydown(e: KeyboardEvent) {
        if (e.key === 'Escape') {
            e.preventDefault();
            e.stopPropagation();
            appStore.queueDrawerOpen = false;
            return;
        }
        if (e.key !== 'Tab' || !isMobileDrawer || !drawerEl) return;
        const focusables = Array.from(
            drawerEl.querySelectorAll<HTMLElement>(
                'button:not([disabled]), [href], input:not([disabled]), [tabindex]:not([tabindex="-1"])',
            ),
        ).filter((el) => el.getClientRects().length > 0);
        if (focusables.length === 0) {
            e.preventDefault();
            return;
        }
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        const active = document.activeElement;
        if (e.shiftKey && (active === first || active === drawerEl)) {
            e.preventDefault();
            last.focus();
        } else if (!e.shiftKey && active === last) {
            e.preventDefault();
            first.focus();
        }
    }

    const reduceMotion =
        typeof window !== 'undefined' &&
        window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;

    // Desktop slides in from the right; mobile rises as a sheet.
    function drawerMotion() {
        if (reduceMotion) return { x: 0, y: 0, duration: 0 };
        return isMobile() ? { x: 0, y: 28, duration: 220 } : { x: 36, duration: 200 };
    }

    // "Reproducir todo" queues the whole library; render only the visible rows.
    let listEl = $state<HTMLDivElement | null>(null);
    const rowHeight = () => (isMobile() ? 60 : 50);

    // Touch/pointer drag-to-reorder on the 6-dot mobile grip handle.
    let dragIndex = $state<number | null>(null);
    let dragStartY = 0;

    function onGripPointerDown(e: PointerEvent, idx: number) {
        e.stopPropagation();
        dragIndex = idx;
        dragStartY = e.clientY;
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    }

    function onGripPointerMove(e: PointerEvent) {
        if (dragIndex === null) return;
        const step = rowHeight();
        const delta = e.clientY - dragStartY;
        if (delta >= step * 0.65 && dragIndex < appStore.playback.queue.length - 1) {
            appStore.moveQueueItem(dragIndex, dragIndex + 1);
            dragIndex += 1;
            dragStartY += step;
        } else if (delta <= -step * 0.65 && dragIndex > 0) {
            appStore.moveQueueItem(dragIndex, dragIndex - 1);
            dragIndex -= 1;
            dragStartY -= step;
        }
    }

    function onGripPointerEnd() {
        dragIndex = null;
    }
    const virtualizer = createVirtualizer<HTMLDivElement, HTMLDivElement>({
        count: 0,
        getScrollElement: () => listEl,
        estimateSize: rowHeight,
        overscan: 8,
    });
    let lastCount = -1;
    let lastListEl: HTMLDivElement | null = null;
    $effect(() => {
        const count = appStore.playback.queue.length;
        const el = listEl;
        if (count === lastCount && el === lastListEl) return;
        lastCount = count;
        lastListEl = el;
        untrack(() => {
            $virtualizer.setOptions({ count, estimateSize: rowHeight });
            $virtualizer.measure();
        });
    });

    function handleSaveQueue(e: Event) {
        e.preventDefault();
        void appStore.saveQueueAsPlaylist(playlistName);
        playlistName = '';
        savingPlaylist = false;
    }
</script>

{#if appStore.queueDrawerOpen}
    <div
        class="queue-mobile-backdrop"
        role="presentation"
        transition:fade={{ duration: reduceMotion ? 0 : 160 }}
        onclick={() => {
            appStore.queueDrawerOpen = false;
        }}
    ></div>
    <aside
        bind:this={drawerEl}
        class="queue-drawer"
        role={isMobileDrawer ? 'dialog' : undefined}
        aria-modal={isMobileDrawer ? 'true' : undefined}
        aria-label="A continuación"
        tabindex="-1"
        transition:fly={drawerMotion()}
        onkeydown={handleDrawerKeydown}
    >
        <div class="drawer-header">
            <div>
                <h3>A continuación</h3>
                <span class="sub tabular-num">
                    {appStore.playback.queue.length} {appStore.playback.queue.length === 1 ? 'canción' : 'canciones'}
                </span>
            </div>
            <div class="header-actions">
                {#if appStore.playback.queue.length > 0}
                    <button
                        class="text-btn"
                        title="Guardar como lista"
                        onclick={() => {
                            savingPlaylist = !savingPlaylist;
                        }}
                    >
                        <ListPlus size={13} />
                        <span>Guardar</span>
                    </button>
                {/if}
                {#if appStore.playback.queue.length > 1}
                    <button
                        class="text-btn"
                        title="Vaciar lo que sigue"
                        onclick={() => appStore.clearQueue()}
                    >
                        <Trash2 size={13} />
                        <span>Vaciar</span>
                    </button>
                {/if}
                <button
                    class="icon-btn"
                    aria-label="Cerrar A continuación"
                    onclick={() => {
                        appStore.queueDrawerOpen = false;
                    }}
                >
                    <X size={16} />
                </button>
            </div>
        </div>

        {#if savingPlaylist && appStore.playback.queue.length > 0}
            <form class="save-form" onsubmit={handleSaveQueue}>
                <input
                    type="text"
                    class="save-input"
                    aria-label="Nombre de la lista"
                    placeholder="Nombre de la lista (opcional)…"
                    bind:value={playlistName}
                />
                <button type="submit" class="save-submit accent-transition">Guardar</button>
            </form>
        {/if}

        <div bind:this={listEl} class="queue-list">
            {#if appStore.playback.queue.length === 0}
                <div class="empty">No hay nada a continuación. Reproduce cualquier canción o álbum para llenarla.</div>
            {:else}
                <div class="virtual-inner" role="list" style="height: {$virtualizer.getTotalSize()}px;">
                {#each $virtualizer.getVirtualItems() as row (row.key)}
                    {@const i = row.index}
                    {@const track = appStore.playback.queue[i]}
                    {#if track}
                    {@const isCurrent = appStore.playback.queueIndex === i}
                    <div
                        class="queue-item"
                        class:current={isCurrent}
                        class:dragging={dragIndex === i}
                        class:arrived={arrivedIndex === i}
                        role="listitem"
                        style="height: {row.size - 2}px; transform: translate3d(0, {row.start}px, 0);"
                        oncontextmenu={(e) =>
                            appStore.openTrackContextMenu(e, track, appStore.playback.queue)}
                    >
                        <button
                            class="mobile-grip-btn"
                            aria-label="Arrastrar para reordenar"
                            onpointerdown={(e) => onGripPointerDown(e, i)}
                            onpointermove={onGripPointerMove}
                            onpointerup={onGripPointerEnd}
                            onpointercancel={onGripPointerEnd}
                        >
                            <GripVertical size={19} />
                        </button>
                        <button
                            class="item-main"
                            onclick={() => void appStore.playFromQueue(i)}
                        >
                            <div class="cover-slot">
                                <CoverArt artworkId={track.artworkId} size={36} rounded="sm" />
                                {#if isCurrent}
                                    <span class="cover-eq-overlay">
                                        <PlayingBars paused={isPaused} />
                                    </span>
                                {/if}
                            </div>
                            <div class="meta">
                                <div class="title truncate">{track.title || track.fileName}</div>
                                <div class="artist truncate">{formatTrackArtist(track)}</div>
                            </div>
                            <span class="dur tabular-num">{formatDuration(track.durationMs)}</span>
                        </button>
                        <div class="item-controls">
                            <button
                                class="row-btn desktop-only"
                                disabled={i === 0}
                                title="Subir"
                                aria-label="Subir canción"
                                onclick={() => {
                                    appStore.moveQueueItem(i, i - 1);
                                    cueArrival(i - 1);
                                }}
                            >
                                <ChevronUp size={13} />
                            </button>
                            <button
                                class="row-btn desktop-only"
                                disabled={i === appStore.playback.queue.length - 1}
                                title="Bajar"
                                aria-label="Bajar canción"
                                onclick={() => {
                                    appStore.moveQueueItem(i, i + 1);
                                    cueArrival(i + 1);
                                }}
                            >
                                <ChevronDown size={13} />
                            </button>
                            <button
                                class="row-btn danger"
                                title="Quitar de la cola"
                                aria-label="Quitar de la cola"
                                onclick={() => appStore.removeFromQueue(i)}
                            >
                                <X size={16} />
                            </button>
                        </div>
                    </div>
                    {/if}
                {/each}
                </div>
            {/if}
        </div>
    </aside>
{/if}

<style>
    /* Overlays the stage from the right instead of reflowing it. */
    .queue-drawer {
        position: absolute;
        top: 0;
        right: 0;
        bottom: 0;
        width: 326px;
        background: var(--bg-side-pane);
        border-left: 1px solid var(--border-subtle);
        display: flex;
        flex-direction: column;
        overflow: hidden;
        z-index: 25;
        box-shadow: var(--shadow-lg);
    }

    /* Desktop: the panel reaches the top edge, but its header clears the floating
       window controls that now sit over the content. */
    @media (min-width: 769px) {
        .queue-drawer {
            padding-top: var(--chrome-top);
        }
    }

    .drawer-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 16px 14px 12px;
    }

    h3 {
        font-size: 16px;
        font-weight: 400;
        letter-spacing: -0.01em;
    }

    .sub {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .header-actions {
        display: flex;
        align-items: center;
        gap: 4px;
    }

    .text-btn {
        display: flex;
        align-items: center;
        gap: 4px;
        font-size: 11.5px;
        color: var(--text-secondary);
        padding: 4px 7px;
        border-radius: var(--radius-sm);
    }

    .text-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .icon-btn {
        width: 28px;
        height: 28px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .icon-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .save-form {
        display: flex;
        gap: 6px;
        padding: 0 12px 10px;
    }

    .save-input {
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

    .save-input:focus {
        border-color: var(--accent-text);
    }

    .save-submit {
        padding: 0 11px;
        height: 30px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12px;
        font-weight: 600;
    }

    .queue-list {
        flex: 1;
        overflow-y: auto;
        padding: 8px;
    }

    .virtual-inner {
        position: relative;
        width: 100%;
    }

    .empty {
        padding: 32px 16px;
        text-align: center;
        color: var(--text-muted);
        font-size: 12.5px;
    }

    .queue-item {
        position: absolute;
        top: 0;
        left: 0;
        width: 100%;
        display: flex;
        align-items: center;
        gap: 2px;
        border-radius: var(--radius-sm);
        padding-right: 4px;
        margin-bottom: 2px;
    }

    /* A just-moved row glows once so the arrival is legible. */
    .queue-item::after {
        content: '';
        position: absolute;
        inset: 0;
        border-radius: inherit;
        background: color-mix(in srgb, var(--accent-color) 18%, transparent);
        opacity: 0;
        pointer-events: none;
    }

    .queue-item.arrived::after {
        animation: queue-arrive 240ms var(--ease-out-quart) both;
    }

    @keyframes queue-arrive {
        from {
            opacity: 1;
        }
        to {
            opacity: 0;
        }
    }

    .queue-item:hover {
        background: var(--bg-hover);
    }

    .queue-item.current {
        background: var(--accent-color-subtle);
    }

    .item-main {
        flex: 1;
        min-width: 0;
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 6px 6px 6px 8px;
        text-align: left;
    }

    .cover-slot {
        position: relative;
        width: 36px;
        height: 36px;
        flex-shrink: 0;
    }

    .cover-eq-overlay {
        position: absolute;
        inset: 0;
        display: grid;
        place-items: center;
        background: rgba(0, 0, 0, 0.56);
        border-radius: var(--cover-radius-sm, var(--radius-sm));
    }

    .meta {
        flex: 1;
        min-width: 0;
    }

    .title {
        font-size: 12.5px;
        font-weight: 500;
    }

    .queue-item.current .title {
        color: var(--accent-text);
        font-weight: 600;
    }

    .artist {
        font-size: var(--type-meta);
        color: var(--text-secondary);
    }

    .dur {
        font-size: 12px;
        color: var(--text-muted);
    }

    .item-controls {
        display: flex;
        align-items: center;
        gap: 1px;
        opacity: 0;
        transition: opacity 140ms var(--ease-out-quart);
    }

    .queue-item:hover .item-controls,
    .queue-item:focus-within .item-controls {
        opacity: 1;
    }

    .row-btn {
        width: 22px;
        height: 22px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }

    .row-btn:hover:not(:disabled) {
        background: var(--bg-active);
        color: var(--text-primary);
    }

    .row-btn.danger:hover {
        color: var(--color-danger);
    }

    .mobile-grip-btn {
        display: none;
    }

    .queue-mobile-backdrop {
        display: none;
    }

    @media (max-width: 768px) {
        .queue-mobile-backdrop {
            display: block;
            position: fixed;
            inset: 0;
            z-index: 120;
            background: rgba(0, 0, 0, 0.72);
        }

        .queue-drawer {
            position: fixed;
            top: auto;
            left: 0;
            right: 0;
            bottom: 0;
            width: 100%;
            height: 78vh;
            max-height: 78vh;
            z-index: 130;
            border-left: none;
            border-top: 1px solid var(--border-strong);
            border-radius: 22px 22px 0 0;
            background: var(--bg-primary);
            padding-bottom: var(--safe-bottom);
            box-shadow: var(--shadow-lg);
        }

        .drawer-header {
            padding: 14px 14px 10px;
            border-bottom: 1px solid var(--border-subtle);
        }

        .icon-btn {
            width: 44px;
            height: 44px;
        }

        .text-btn {
            min-height: 44px;
            padding: 0 12px;
            font-size: 13px;
        }

        .queue-item {
            min-height: 58px;
            border-radius: var(--radius-lg);
        }

        .queue-item.dragging {
            background: var(--bg-active);
            box-shadow: var(--shadow-md);
            z-index: 4;
        }

        .mobile-grip-btn {
            display: grid;
            place-items: center;
            width: 44px;
            height: 44px;
            border-radius: var(--radius-md);
            color: var(--text-muted);
            touch-action: none;
            cursor: grab;
            flex-shrink: 0;
        }

        .mobile-grip-btn:active {
            color: var(--text-primary);
            background: var(--bg-active);
            cursor: grabbing;
        }

        .desktop-only {
            display: none;
        }

        .item-controls {
            opacity: 1;
            gap: 2px;
        }

        .row-btn {
            width: 44px;
            height: 44px;
            border-radius: 50%;
        }
    }
</style>
