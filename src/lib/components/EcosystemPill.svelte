<script lang="ts">
    import { onMount } from 'svelte';
    import { Monitor } from 'lucide-svelte';
    import { getLanSyncNowPlayingCmd, isTauriRuntime } from '../api';
    import { appStore } from '../stores/app.svelte';
    import type { SyncNowPlaying } from '../types';
    import CoverArt from './CoverArt.svelte';

    let remote = $state<SyncNowPlaying | null>(null);
    let now = $state(Date.now());

    const paired = $derived(Boolean(appStore.savedSyncPairing));
    const visible = $derived(paired && Boolean(remote?.title));
    const playing = $derived(Boolean(remote?.isPlaying));

    // Extrapolate the PC position from the last poll so the line keeps moving.
    const positionMs = $derived.by(() => {
        if (!remote) return 0;
        const drift = playing && remote.updatedAt > 0 ? Math.max(0, now - remote.updatedAt) : 0;
        const pos = remote.positionMs + drift;
        return remote.durationMs > 0 ? Math.min(pos, remote.durationMs) : pos;
    });
    const progress = $derived(remote && remote.durationMs > 0 ? positionMs / remote.durationMs : 0);

    // The mirrored library usually has the same track, so its cover can travel too.
    const artworkId = $derived.by(() => {
        const np = remote;
        if (!np?.title) return null;
        const title = np.title.trim().toLowerCase();
        const artist = np.artist?.trim().toLowerCase() ?? '';
        const hit = appStore.tracks.find((track) => {
            if (track.title.trim().toLowerCase() !== title) return false;
            if (!artist) return true;
            const names = (track.artists.length > 0 ? track.artists : track.albumArtists)
                .join(', ')
                .toLowerCase();
            return names === artist;
        });
        return hit?.artworkId ?? null;
    });

    let polling = false;
    async function poll() {
        if (polling || document.hidden) return;
        if (!appStore.savedSyncPairing) {
            remote = null;
            return;
        }
        polling = true;
        try {
            remote = await getLanSyncNowPlayingCmd();
        } catch {
            remote = null;
        } finally {
            polling = false;
        }
    }

    onMount(() => {
        if (!isTauriRuntime()) return;
        void appStore.loadSyncPairing();
        void poll();
        const pollTimer = setInterval(() => void poll(), 4000);
        const tick = setInterval(() => {
            if (playing) now = Date.now();
        }, 1000);
        const onVisible = () => {
            if (!document.hidden) void poll();
        };
        document.addEventListener('visibilitychange', onVisible);
        return () => {
            clearInterval(pollTimer);
            clearInterval(tick);
            document.removeEventListener('visibilitychange', onVisible);
        };
    });
</script>

{#if visible}
    <aside
        class="eco-pill"
        class:with-local={Boolean(appStore.playback.currentTrack)}
        aria-label="Reproducción en {remote?.device ?? 'PC'}"
    >
        <span class="eco-device" title={remote?.device ?? 'PC'}>
            <Monitor size={13} />
            <span class="eco-device-name truncate">{remote?.device || 'PC'}</span>
        </span>
        <CoverArt
            artworkId={artworkId}
            alt={remote?.album ?? remote?.title ?? 'Reproduciendo en PC'}
            size={34}
            rounded="sm"
        />
        <span class="eco-meta">
            <span class="eco-title truncate" aria-live="polite">{remote?.title}</span>
            <span class="eco-sub truncate">
                {remote?.artist ?? 'En tu PC'}{#if !playing} · En pausa{/if}
            </span>
        </span>
        <span class="eco-wave" class:paused={!playing} aria-hidden="true">
            <i></i><i></i><i></i>
        </span>
        <span class="eco-progress" aria-hidden="true">
            <span style:transform={`scaleX(${Math.max(0, Math.min(1, progress))})`}></span>
        </span>
    </aside>
{/if}

<style>
    .eco-pill {
        position: fixed;
        right: 16px;
        bottom: calc(var(--footer-height) + 12px);
        z-index: 35;
        display: flex;
        align-items: center;
        gap: 9px;
        width: max-content;
        max-width: min(380px, calc(100vw - 32px));
        padding: 7px 12px 7px 10px;
        border-radius: 999px;
        background: var(--surface-card);
        border: 1px solid var(--surface-card-border);
        box-shadow: var(--surface-card-shadow);
        overflow: hidden;
        animation: eco-in 420ms var(--ease-out-quart) both;
    }

    .eco-device {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        flex: 0 0 auto;
        max-width: 112px;
        padding: 3px 8px;
        border-radius: 999px;
        font-family: var(--font-mono);
        font-size: 9.5px;
        font-weight: 500;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        color: var(--accent-text);
        box-shadow: inset 0 0 0 1px var(--border-subtle);
    }

    .eco-device-name {
        min-width: 0;
    }

    .eco-meta {
        display: flex;
        flex-direction: column;
        gap: 1px;
        min-width: 0;
        flex: 1 1 auto;
    }

    .eco-title {
        font-size: 12.5px;
        font-weight: 600;
        letter-spacing: -0.01em;
        color: var(--text-primary);
    }

    .eco-sub {
        font-size: 11px;
        color: var(--text-muted);
    }

    /* Three bars that breathe only while the PC is actually playing. */
    .eco-wave {
        display: inline-flex;
        align-items: flex-end;
        gap: 2px;
        flex: 0 0 auto;
        height: 14px;
    }

    .eco-wave i {
        width: 2px;
        height: 100%;
        border-radius: 1px;
        background: var(--accent-color);
        transform-origin: bottom;
        animation: eco-bar 900ms ease-in-out infinite alternate;
    }

    .eco-wave i:nth-child(2) {
        animation-delay: 160ms;
        animation-duration: 720ms;
    }

    .eco-wave i:nth-child(3) {
        animation-delay: 320ms;
        animation-duration: 1040ms;
    }

    .eco-wave.paused i {
        animation: none;
        transform: scaleY(0.3);
        opacity: 0.55;
    }

    .eco-progress {
        position: absolute;
        left: 10px;
        right: 10px;
        bottom: 3px;
        height: 1.5px;
        overflow: hidden;
        border-radius: 1px;
        background: var(--border-subtle);
    }

    .eco-progress > span {
        display: block;
        height: 100%;
        width: 100%;
        transform-origin: left center;
        background: var(--accent-color);
        transition: transform 900ms linear;
    }

    @keyframes eco-bar {
        from {
            transform: scaleY(0.25);
            opacity: 0.55;
        }
        to {
            transform: scaleY(1);
            opacity: 1;
        }
    }

    @keyframes eco-in {
        from {
            opacity: 0;
            transform: translate3d(0, 10px, 0);
        }
        to {
            opacity: 1;
            transform: none;
        }
    }

    @media (max-width: 768px) {
        .eco-pill {
            left: 10px;
            right: 10px;
            bottom: calc(var(--mobile-nav-height) + var(--safe-bottom) + 10px);
            max-width: none;
        }

        .eco-pill.with-local {
            bottom: calc(
                var(--mobile-nav-height) + var(--mobile-mini-bar-height) + var(--safe-bottom) + 10px
            );
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .eco-pill,
        .eco-wave i {
            animation: none;
        }
    }
</style>
