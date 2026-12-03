<script lang="ts">
    import { RefreshCw } from 'lucide-svelte';
    import { onMount } from 'svelte';
    import type { LyricsResult } from '../types';

    interface Props {
        lyrics: LyricsResult | null;
        loading: boolean;
        positionMs: number;
        onSeek: (positionMs: number) => void;
        onRefresh: () => void;
    }

    let { lyrics, loading, positionMs, onSeek, onRefresh }: Props = $props();

    let scrollContainer = $state<HTMLDivElement | null>(null);
    let manualScrollPaused = $state(false);
    let reducedMotion = $state(false);
    let manualResumeTimer: ReturnType<typeof setTimeout> | null = null;
    let lastAutoScrolledIndex = -1;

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

    onMount(() => {
        if (window.matchMedia) {
            const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
            reducedMotion = mq.matches;
            const listener = (e: MediaQueryListEvent) => {
                reducedMotion = e.matches;
            };
            mq.addEventListener('change', listener);
            return () => {
                mq.removeEventListener('change', listener);
                if (manualResumeTimer) clearTimeout(manualResumeTimer);
            };
        }
        return () => {
            if (manualResumeTimer) clearTimeout(manualResumeTimer);
        };
    });

    function pauseAutoScrollFor3s() {
        manualScrollPaused = true;
        if (manualResumeTimer) clearTimeout(manualResumeTimer);
        manualResumeTimer = setTimeout(() => {
            manualScrollPaused = false;
            lastAutoScrolledIndex = -1;
        }, 3000);
    }

    // Auto-center active line when it changes (unless user manually scrolled in the last 3s)
    $effect(() => {
        const idx = activeLineIndex;
        const paused = manualScrollPaused;
        const container = scrollContainer;

        if (!container || paused || idx < 0 || idx === lastAutoScrolledIndex) return;

        const el = container.querySelector<HTMLButtonElement>(`[data-line-index="${idx}"]`);
        if (!el) return;

        lastAutoScrolledIndex = idx;
        const targetTop = el.offsetTop - container.clientHeight / 2 + el.clientHeight / 2;
        container.scrollTo({
            top: Math.max(0, targetTop),
            behavior: reducedMotion ? 'auto' : 'smooth',
        });
    });

    // Reset auto-scroll tracker when lyrics object changes
    $effect(() => {
        void lyrics;
        lastAutoScrolledIndex = -1;
    });
</script>

<div class="lyrics-root">
    {#if loading}
        <div class="state-box">
            <div class="spinner"></div>
            <p>Searching for lyrics…</p>
        </div>
    {:else if lyrics && lyrics.isSynced && lyrics.lines.length > 0}
        <div
            bind:this={scrollContainer}
            class="synced-viewport"
            role="region"
            aria-label="Synced lyrics"
            onwheel={pauseAutoScrollFor3s}
            ontouchstart={pauseAutoScrollFor3s}
            onpointerdown={pauseAutoScrollFor3s}
        >
            <div class="lyrics-spacer"></div>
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
        <div class="lyrics-meta">
            <span>Source: {lyrics.source.toUpperCase()}</span>
            {#if manualScrollPaused}
                <span class="pause-pill">Auto-scroll paused</span>
            {/if}
        </div>
    {:else if lyrics && lyrics.text.trim().length > 0}
        <div class="unsynced-viewport">
            <pre class="plain-lyrics">{lyrics.text}</pre>
            <div class="lyrics-meta">
                <span>Source: {lyrics.source.toUpperCase()} (Unsynced)</span>
            </div>
        </div>
    {:else}
        <div class="state-box">
            <p>No lyrics found for this track.</p>
            <button class="retry-btn" onclick={onRefresh}>
                <RefreshCw size={14} />
                <span>Retry lookup</span>
            </button>
        </div>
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
        overflow-y: auto;
        padding: 0 28px;
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 14px;
        scrollbar-width: none;
        -webkit-mask-image: linear-gradient(
            to bottom,
            transparent 0%,
            rgba(0, 0, 0, 0.9) 16%,
            #000000 32%,
            #000000 68%,
            rgba(0, 0, 0, 0.9) 84%,
            transparent 100%
        );
        mask-image: linear-gradient(
            to bottom,
            transparent 0%,
            rgba(0, 0, 0, 0.9) 16%,
            #000000 32%,
            #000000 68%,
            rgba(0, 0, 0, 0.9) 84%,
            transparent 100%
        );
    }

    .synced-viewport::-webkit-scrollbar {
        display: none;
    }

    .lyrics-spacer {
        height: 38%;
        flex-shrink: 0;
    }

    .lyric-line {
        max-width: 680px;
        width: 100%;
        text-align: center;
        font-size: 23px;
        font-weight: 700;
        line-height: 1.35;
        letter-spacing: -0.02em;
        color: var(--text-primary);
        padding: 6px 12px;
        border-radius: var(--radius-md);
        opacity: 0.34;
        transform: scale(0.94);
        transform-origin: center center;
        will-change: transform, opacity;
        transition:
            transform 260ms cubic-bezier(0.22, 1, 0.36, 1),
            opacity 260ms ease;
    }

    .lyric-line:hover {
        opacity: 0.78;
    }

    .lyric-line.past {
        opacity: 0.42;
    }

    .lyric-line.active {
        opacity: 1;
        transform: scale(1.04);
        color: var(--text-primary);
        text-shadow: 0 2px 20px var(--accent-color-muted);
    }

    .unsynced-viewport {
        flex: 1;
        overflow-y: auto;
        padding: 24px 32px;
        display: flex;
        flex-direction: column;
        align-items: center;
    }

    .plain-lyrics {
        max-width: 640px;
        width: 100%;
        white-space: pre-wrap;
        font-family: inherit;
        font-size: 16px;
        line-height: 1.75;
        color: var(--text-primary);
        text-align: center;
    }

    .lyrics-meta {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 12px;
        padding: 8px 16px;
        font-size: 11px;
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .pause-pill {
        padding: 2px 8px;
        border-radius: 999px;
        background: var(--accent-color-muted);
        color: var(--accent-color);
        font-weight: 500;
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
        background: var(--bg-elevated);
        border: 1px solid var(--border-subtle);
        color: var(--text-primary);
        font-size: 12.5px;
    }

    .retry-btn:hover {
        border-color: var(--accent-color);
    }

    .spinner {
        width: 24px;
        height: 24px;
        border-radius: 50%;
        border: 2px solid var(--border-strong);
        border-top-color: var(--accent-color);
        animation: spin 0.8s linear infinite;
    }

    @keyframes spin {
        to {
            transform: rotate(360deg);
        }
    }
</style>
