<script lang="ts">
    import { Keyboard, X } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';

    const shortcutGroups = [
        {
            title: 'Playback',
            items: [
                { keys: ['Space'], desc: 'Play / Pause' },
                { keys: ['Ctrl', '→'], desc: 'Next track' },
                { keys: ['Ctrl', '←'], desc: 'Previous track' },
                { keys: ['Shift', '→'], desc: 'Seek forward 10 seconds' },
                { keys: ['Shift', '←'], desc: 'Seek backward 10 seconds' },
                { keys: ['M'], desc: 'Mute / Unmute' },
            ],
        },
        {
            title: 'Views & Tools',
            items: [
                { keys: ['F'], desc: 'Toggle Now Playing' },
                { keys: ['L'], desc: 'Open Now Playing Lyrics' },
                { keys: ['E'], desc: 'Toggle 10-Band Equalizer' },
                { keys: ['Ctrl', 'K'], desc: 'Focus library search' },
                { keys: ['?'], desc: 'Show keyboard shortcuts' },
                { keys: ['Esc'], desc: 'Close modal, drawer, or Now Playing' },
            ],
        },
    ];
</script>

{#if appStore.shortcutsModalOpen}
    <div
        class="sc-backdrop"
        role="presentation"
        onclick={() => {
            appStore.shortcutsModalOpen = false;
        }}
    >
        <div
            class="sc-modal"
            role="dialog"
            aria-modal="true"
            aria-label="Keyboard shortcuts"
            tabindex="-1"
            onclick={(e) => e.stopPropagation()}
            onkeydown={(e) => {
                if (e.key === 'Escape') appStore.shortcutsModalOpen = false;
            }}
        >
            <header class="sc-header">
                <div class="sc-title">
                    <Keyboard size={17} class="sc-glyph" />
                    <h2>Keyboard Shortcuts</h2>
                </div>
                <button
                    class="close-btn"
                    aria-label="Close shortcuts"
                    onclick={() => {
                        appStore.shortcutsModalOpen = false;
                    }}
                >
                    <X size={16} />
                </button>
            </header>

            <div class="sc-grid">
                {#each shortcutGroups as group (group.title)}
                    <div class="sc-group">
                        <h3>{group.title}</h3>
                        <div class="sc-list">
                            {#each group.items as item (item.desc)}
                                <div class="sc-row">
                                    <span class="sc-desc">{item.desc}</span>
                                    <span class="sc-keys">
                                        {#each item.keys as k, idx (k)}
                                            {#if idx > 0}<span class="plus">+</span>{/if}
                                            <kbd>{k}</kbd>
                                        {/each}
                                    </span>
                                </div>
                            {/each}
                        </div>
                    </div>
                {/each}
            </div>
        </div>
    </div>
{/if}

<style>
    .sc-backdrop {
        position: fixed;
        inset: 0;
        z-index: 160;
        background: rgba(0, 0, 0, 0.52);
        display: grid;
        place-items: center;
        padding: 20px;
        animation: dp-fade-scale-in 170ms var(--ease-out-quart) both;
    }

    .sc-modal {
        width: min(560px, 92vw);
        background: var(--bg-elevated);
        border: 1px solid var(--border-strong);
        border-radius: var(--radius-lg);
        box-shadow: var(--shadow-lg);
        padding: 18px 20px 22px;
        display: flex;
        flex-direction: column;
        gap: 16px;
        outline: none;
    }

    .sc-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
    }

    .sc-title {
        display: flex;
        align-items: center;
        gap: 9px;
    }

    .sc-title :global(.sc-glyph) {
        color: var(--accent-color);
    }

    h2 {
        font-size: 16px;
        font-weight: 500;
    }

    .close-btn {
        width: 28px;
        height: 28px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .close-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .sc-grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
        gap: 18px;
    }

    .sc-group {
        display: flex;
        flex-direction: column;
        gap: 8px;
    }

    h3 {
        font-size: 11.5px;
        font-weight: 600;
        text-transform: uppercase;
        letter-spacing: 0.06em;
        color: var(--accent-color);
    }

    .sc-list {
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .sc-row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
        padding: 5px 8px;
        border-radius: var(--radius-sm);
        background: var(--bg-primary);
    }

    .sc-desc {
        font-size: 12.5px;
        color: var(--text-secondary);
    }

    .sc-keys {
        display: inline-flex;
        align-items: center;
        gap: 3px;
        flex-shrink: 0;
    }

    .plus {
        font-size: 10px;
        color: var(--text-muted);
    }

    kbd {
        font-family: var(--font-mono);
        font-size: 11px;
        padding: 2px 6px;
        border-radius: 4px;
        background: var(--bg-elevated);
        border: 1px solid var(--border-strong);
        color: var(--text-primary);
    }
</style>
