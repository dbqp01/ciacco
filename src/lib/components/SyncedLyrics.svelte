<script lang="ts">
    import { RefreshCw } from 'lucide-svelte';
    import { onMount } from 'svelte';
    import { MediaQuery } from 'svelte/reactivity';
    import type { LyricsResult } from '../types';

    interface Props {
        lyrics: LyricsResult | null;
        loading: boolean;
        positionMs: number;
        levelLow?: number;
        onSeek: (positionMs: number) => void;
        onRefresh: () => void;
    }

    let { lyrics, loading, positionMs, levelLow = 0, onSeek, onRefresh }: Props = $props();

    let scrollContainer = $state<HTMLDivElement | null>(null);
    let manualScrollPaused = $state(false);
    const reducedMotionQuery = new MediaQuery('(prefers-reduced-motion: reduce)');
    let reducedMotion = $derived(reducedMotionQuery.current);
    let bassEnergy = $derived(
        reducedMotion ? 0 : Math.max(0, Math.min(1, Number.isFinite(levelLow) ? levelLow * 2.2 : 0)),
    );
    let manualResumeTimer: ReturnType<typeof setTimeout> | null = null;
    let lastAutoScrolledIndex = -1;
    let replaceArmed = $state(false);
    let replaceTimer: ReturnType<typeof setTimeout> | null = null;

    let activeLineIndex = $derived.by(() => {
        if (!lyrics || !lyrics.isSynced || lyrics.lines.length === 0) return -1;
        const lines = lyrics.lines;
        let active = -1;
        for (let i = 0; i < lines.length; i++) {
            if (positionMs + 120 >= lines[i].timeMs) {
                active = i;
            } else {
                break;
            }
        }
        return active;
    });

    onMount(() => () => {
        if (manualResumeTimer) clearTimeout(manualResumeTimer);
        if (replaceTimer) clearTimeout(replaceTimer);
    });

    function handleReplace() {
        if (!replaceArmed) {
            replaceArmed = true;
            if (replaceTimer) clearTimeout(replaceTimer);
            replaceTimer = setTimeout(() => {
                replaceArmed = false;
            }, 3000);
            return;
        }
        if (replaceTimer) clearTimeout(replaceTimer);
        replaceArmed = false;
        onRefresh();
    }

    function pauseAutoScrollFor3s() {
        manualScrollPaused = true;
        if (manualResumeTimer) clearTimeout(manualResumeTimer);
        manualResumeTimer = setTimeout(() => {
            manualScrollPaused = false;
            lastAutoScrolledIndex = -1;
        }, 3000);
    }

    $effect(() => {
        const idx = activeLineIndex;
        const paused = manualScrollPaused;
        const container = scrollContainer;

        if (!container || paused || idx < 0 || idx === lastAutoScrolledIndex) return;

        const el = container.querySelector<HTMLButtonElement>(`[data-line-index="${idx}"]`);
        if (!el) return;

        lastAutoScrolledIndex = idx;
        // No top spacer: early lines clamp at 0 and sit at the top; later ones settle in the centre.
        const targetTop = el.offsetTop - container.clientHeight / 2 + el.clientHeight / 2;
        container.scrollTo({
            top: Math.max(0, targetTop),
            behavior: reducedMotion ? 'auto' : 'smooth',
        });
    });

    $effect(() => {
        void lyrics;
        lastAutoScrolledIndex = -1;
    });
</script>

<div class="lyrics-root">
    {#if loading}
        <div class="state-box">
            <div class="spinner"></div>
            <p>Buscando la letra…</p>
        </div>
    {:else if lyrics && lyrics.isSynced && lyrics.lines.length > 0}
        <div
            bind:this={scrollContainer}
            class="synced-viewport"
            style="--lyric-bass: {bassEnergy.toFixed(3)};"
            role="region"
            aria-label="Letra sincronizada"
            onwheel={pauseAutoScrollFor3s}
            ontouchstart={pauseAutoScrollFor3s}
            onpointerdown={pauseAutoScrollFor3s}
        >
            {#each lyrics.lines as line, i (`${line.timeMs}-${i}`)}
                {@const isActive = i === activeLineIndex}
                {@const isPast = activeLineIndex >= 0 && i < activeLineIndex}
                <button
                    data-line-index={i}
                    class="lyric-line"
                    class:active={isActive}
                    class:past={isPast}
                    onclick={() => {
                        manualScrollPaused = false;
                        if (manualResumeTimer) clearTimeout(manualResumeTimer);
                        onSeek(line.timeMs);
                    }}
                >
                    {line.text || '♪'}
                </button>
            {/each}
            <div class="lyrics-spacer"></div>
        </div>
        {#if manualScrollPaused}
            <div class="pause-pill">Desplazamiento automático en pausa</div>
        {/if}
    {:else if lyrics && lyrics.text.trim().length > 0}
        <div class="unsynced-viewport">
            <pre class="plain-lyrics">{lyrics.text}</pre>
        </div>
    {:else}
        <div class="state-box">
            <p>No encontramos la letra de esta canción.</p>
            <button class="retry-btn" onclick={onRefresh}>
                <RefreshCw size={14} />
                <span>Buscar de nuevo</span>
            </button>
        </div>
    {/if}

    {#if !loading && lyrics && (lyrics.lines.length > 0 || lyrics.text.trim().length > 0)}
        <button
            class="replace-btn"
            class:armed={replaceArmed}
            onclick={handleReplace}
            title={replaceArmed
                ? 'Pulsa otra vez para reemplazar la letra local'
                : 'Buscar en línea y reemplazar la letra local'}
            aria-label={replaceArmed
                ? 'Confirmar reemplazo de la letra'
                : 'Buscar la letra en línea y reemplazar la local'}
        >
            <RefreshCw size={12} />
            {#if replaceArmed}<span>¿Reemplazar?</span>{/if}
        </button>
    {/if}
</div>

<style>
    .lyrics-root {
        display: flex;
        flex-direction: column;
        height: 100%;
        width: 100%;
        position: relative;
        overflow: hidden;
    }

    .synced-viewport {
        flex: 1;
        position: relative;
        overflow-y: auto;
        padding: 24px 24px 0;
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 16px;
        scrollbar-width: none;
        -webkit-mask-image: linear-gradient(
            to bottom,
            transparent 0,
            #000000 24px,
            #000000 70%,
            rgba(0, 0, 0, 0.9) 86%,
            transparent 100%
        );
        mask-image: linear-gradient(
            to bottom,
            transparent 0,
            #000000 24px,
            #000000 70%,
            rgba(0, 0, 0, 0.9) 86%,
            transparent 100%
        );
    }

    .synced-viewport::-webkit-scrollbar {
        display: none;
    }

    /* Bottom only: lets the last lines rise to the centre. */
    .lyrics-spacer {
        height: 50%;
        flex-shrink: 0;
    }

    .lyric-line {
        width: 100%;
        text-align: left;
        font-size: 24px;
        font-weight: 500;
        line-height: 1.34;
        letter-spacing: -0.02em;
        color: var(--text-primary);
        padding: 4px 0;
        opacity: 0.62;
        transform: scale(0.96);
        transform-origin: left center;
        will-change: transform, opacity;
        transition:
            transform 260ms var(--ease-out-quart),
            opacity 260ms ease;
    }

    .lyric-line:hover {
        opacity: 0.85;
    }

    .lyric-line.past {
        opacity: 0.64;
    }

    .lyric-line.active {
        opacity: calc(0.94 + var(--lyric-bass, 0) * 0.06);
        font-weight: 600;
        transform: scale(calc(1.02 + var(--lyric-bass, 0) * 0.03));
        color: var(--text-primary);
        text-shadow: 0 2px 26px var(--accent-color-muted);
    }

    @media (prefers-reduced-motion: reduce) {
        .lyric-line.active {
            opacity: 1;
            transform: scale(1.02);
        }
    }

    .unsynced-viewport {
        flex: 1;
        overflow-y: auto;
        padding: 16px 24px 36px;
    }

    .plain-lyrics {
        white-space: pre-wrap;
        font-family: inherit;
        font-size: 17px;
        line-height: 1.8;
        color: var(--text-primary);
    }

    .pause-pill {
        position: absolute;
        bottom: 12px;
        right: 20px;
        padding: 4px 10px;
        border-radius: 999px;
        background: var(--accent-color-muted);
        color: var(--accent-text);
        font-size: 11.5px;
        font-weight: 600;
    }

    .state-box {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 12px;
        color: var(--text-secondary);
    }

    .retry-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 7px 14px;
        border-radius: var(--radius-sm);
        background: var(--bg-hover);
        border: 1px solid var(--border-subtle);
        color: var(--text-primary);
        font-size: 12.5px;
    }

    .retry-btn:hover {
        border-color: var(--accent-text);
    }

    .replace-btn {
        position: absolute;
        top: 10px;
        right: 14px;
        z-index: 2;
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 5px 9px;
        border-radius: 999px;
        background: color-mix(in oklab, var(--bg-elevated) 88%, transparent);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
        font-size: 11.5px;
        font-weight: 500;
        opacity: 0.7;
        transition:
            opacity 160ms ease,
            border-color 160ms ease,
            color 160ms ease;
    }

    .replace-btn:hover,
    .replace-btn:focus-visible {
        opacity: 1;
        color: var(--text-primary);
        border-color: var(--border-strong);
    }

    .replace-btn.armed {
        opacity: 1;
        color: var(--text-primary);
        border-color: var(--accent-text);
    }

    .spinner {
        width: 24px;
        height: 24px;
        border-radius: 50%;
        border: 2px solid var(--border-strong);
        border-top-color: var(--accent-text);
        animation: spin 0.8s linear infinite;
    }

    @keyframes spin {
        to {
            transform: rotate(360deg);
        }
    }

    @media (max-width: 768px) {
        .synced-viewport {
            padding: 24px 18px 0;
            gap: 14px;
        }

        .lyric-line {
            font-size: 20px;
            line-height: 1.38;
        }

        .unsynced-viewport {
            padding: 12px 18px 28px;
        }

        .plain-lyrics {
            font-size: 15.5px;
        }
    }
</style>
