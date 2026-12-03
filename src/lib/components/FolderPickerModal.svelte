<script lang="ts">
    import {
        Check,
        ChevronRight,
        CornerLeftUp,
        Folder,
        FolderOpen,
        Keyboard,
        LoaderCircle,
        X,
    } from 'lucide-svelte';
    import { listDirectoryEntries } from '../api';
    import type { DirectoryListing } from '../types';

    interface Props {
        open: boolean;
        initialPath?: string;
        onSelect: (path: string) => void;
        onClose: () => void;
    }

    let { open, initialPath, onSelect, onClose }: Props = $props();

    let listing = $state<DirectoryListing | null>(null);
    let loading = $state(false);
    let errorMsg = $state<string | null>(null);
    let showManualInput = $state(false);
    let manualPath = $state('');

    let requestCounter = 0;

    async function loadPath(targetPath?: string) {
        const reqId = ++requestCounter;
        loading = true;
        errorMsg = null;
        try {
            const res = await listDirectoryEntries(targetPath);
            if (reqId !== requestCounter) return;
            listing = res;
            manualPath = res.currentPath;
        } catch (err) {
            if (reqId !== requestCounter) return;
            errorMsg = err instanceof Error ? err.message : String(err);
        } finally {
            if (reqId === requestCounter) {
                loading = false;
            }
        }
    }

    $effect(() => {
        if (open) {
            showManualInput = false;
            errorMsg = null;
            void loadPath(initialPath);
        }
    });

    function handleSelectCurrent() {
        const chosen = listing?.currentPath?.trim();
        if (!chosen) return;
        onSelect(chosen);
        onClose();
    }

    function handleManualSubmit(e: Event) {
        e.preventDefault();
        const trimmed = manualPath.trim();
        if (!trimmed) return;
        void loadPath(trimmed);
    }

    function handleSelectManual() {
        const trimmed = manualPath.trim();
        if (!trimmed) return;
        onSelect(trimmed);
        onClose();
    }

    function isQuickActive(path: string): boolean {
        if (!listing) return false;
        const a = listing.currentPath.replace(/[\\/]+$/, '').toLowerCase();
        const b = path.replace(/[\\/]+$/, '').toLowerCase();
        return a === b;
    }
</script>

{#if open}
    <div
        class="fp-backdrop"
        role="presentation"
        onclick={onClose}
    >
        <div
            class="fp-panel"
            role="dialog"
            aria-modal="true"
            aria-label="Choose music folder"
            tabindex="-1"
            onclick={(e) => e.stopPropagation()}
            onkeydown={(e) => {
                if (e.key === 'Escape') onClose();
            }}
        >
            <div class="fp-sheet-handle" aria-hidden="true"></div>

            <header class="fp-header">
                <div class="fp-title-wrap">
                    <FolderOpen size={18} class="fp-glyph" />
                    <div>
                        <h2>Choose Music Folder</h2>
                        <p class="fp-sub">Browse into any folder, then select it below.</p>
                    </div>
                </div>
                <button
                    type="button"
                    class="fp-close-btn"
                    aria-label="Close folder picker"
                    onclick={onClose}
                >
                    <X size={16} />
                </button>
            </header>

            {#if listing && listing.quickPaths.length > 0}
                <div class="fp-quick-bar" aria-label="Quick locations">
                    {#each listing.quickPaths as qp (qp.path)}
                        <button
                            type="button"
                            class="fp-chip"
                            class:active={isQuickActive(qp.path)}
                            onclick={() => void loadPath(qp.path)}
                        >
                            {qp.name}
                        </button>
                    {/each}
                </div>
            {/if}

            <div class="fp-path-bar">
                <button
                    type="button"
                    class="fp-up-btn"
                    title="Go up one folder"
                    aria-label="Go up one folder"
                    disabled={loading || !listing?.parentPath}
                    onclick={() => {
                        if (listing?.parentPath) {
                            void loadPath(listing.parentPath);
                        }
                    }}
                >
                    <CornerLeftUp size={15} />
                    <span>Up</span>
                </button>

                <div class="fp-current-path" title={listing?.currentPath ?? ''}>
                    <span class="truncate">{listing?.currentPath ?? 'Loading…'}</span>
                </div>

                <button
                    type="button"
                    class="fp-manual-toggle"
                    class:active={showManualInput}
                    title="Enter folder path manually"
                    aria-label="Enter folder path manually"
                    onclick={() => {
                        showManualInput = !showManualInput;
                    }}
                >
                    <Keyboard size={15} />
                </button>
            </div>

            {#if showManualInput}
                <form class="fp-manual-form" onsubmit={handleManualSubmit}>
                    <input
                        type="text"
                        class="fp-manual-input"
                        placeholder="/storage/emulated/0/Syncthing/Music"
                        bind:value={manualPath}
                    />
                    <button
                        type="submit"
                        class="fp-manual-btn"
                        disabled={!manualPath.trim() || loading}
                    >
                        Go
                    </button>
                    <button
                        type="button"
                        class="fp-manual-btn accent"
                        disabled={!manualPath.trim()}
                        onclick={handleSelectManual}
                    >
                        Use
                    </button>
                </form>
            {/if}

            <div class="fp-body">
                {#if loading && !listing}
                    <div class="fp-state">
                        <LoaderCircle size={20} class="fp-spin" />
                        <span>Loading folders…</span>
                    </div>
                {:else if errorMsg}
                    <div class="fp-error">
                        <p>{errorMsg}</p>
                        <button
                            type="button"
                            class="fp-retry-btn"
                            onclick={() => void loadPath()}
                        >
                            Back to default storage
                        </button>
                    </div>
                {:else if listing && listing.entries.length === 0}
                    <div class="fp-state">
                        <Folder size={22} />
                        <span>No subfolders here — tap "Select this folder" below to use it.</span>
                    </div>
                {:else if listing}
                    <div class="fp-list">
                        {#each listing.entries as entry (entry.path)}
                            <button
                                type="button"
                                class="fp-row"
                                disabled={loading}
                                onclick={() => void loadPath(entry.path)}
                            >
                                <Folder size={17} class="fp-row-icon" />
                                <span class="fp-row-name truncate">{entry.name}</span>
                                <ChevronRight size={15} class="fp-row-chevron" />
                            </button>
                        {/each}
                    </div>
                {/if}
            </div>

            <footer class="fp-footer">
                <button type="button" class="fp-cancel-btn" onclick={onClose}>
                    Cancel
                </button>
                <button
                    type="button"
                    class="fp-select-btn accent-transition"
                    disabled={!listing?.currentPath}
                    onclick={handleSelectCurrent}
                >
                    <Check size={15} />
                    <span>Select this folder</span>
                </button>
            </footer>
        </div>
    </div>
{/if}

<style>
    .fp-backdrop {
        position: fixed;
        inset: 0;
        z-index: 950;
        background: rgba(0, 0, 0, 0.62);
        backdrop-filter: blur(4px);
        display: flex;
        align-items: center;
        justify-content: center;
        padding: 16px;
    }

    .fp-panel {
        width: 100%;
        max-width: 520px;
        max-height: 78vh;
        display: flex;
        flex-direction: column;
        background: var(--bg-secondary);
        border: 1px solid var(--border-strong);
        border-radius: var(--radius-lg);
        box-shadow: var(--shadow-lg);
        overflow: hidden;
    }

    .fp-sheet-handle {
        display: none;
    }

    .fp-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding: 16px 18px 12px;
        border-bottom: 1px solid var(--border-subtle);
        flex-shrink: 0;
    }

    .fp-title-wrap {
        display: flex;
        align-items: center;
        gap: 10px;
        min-width: 0;
    }

    .fp-title-wrap :global(.fp-glyph) {
        color: var(--accent-color);
        flex-shrink: 0;
    }

    .fp-header h2 {
        font-size: 15px;
        font-weight: 600;
        color: var(--text-primary);
        margin: 0;
    }

    .fp-sub {
        font-size: 11.5px;
        color: var(--text-muted);
        margin: 2px 0 0;
    }

    .fp-close-btn {
        width: 30px;
        height: 30px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
        flex-shrink: 0;
    }

    .fp-close-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .fp-quick-bar {
        display: flex;
        align-items: center;
        gap: 6px;
        padding: 10px 16px 6px;
        overflow-x: auto;
        flex-shrink: 0;
    }

    .fp-chip {
        padding: 5px 11px;
        border-radius: 999px;
        background: var(--bg-primary);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
        font-size: 12px;
        font-weight: 500;
        white-space: nowrap;
        flex-shrink: 0;
    }

    .fp-chip:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .fp-chip.active {
        background: var(--accent-soft);
        border-color: var(--accent-ring);
        color: var(--accent-color);
    }

    .fp-path-bar {
        display: flex;
        align-items: center;
        gap: 8px;
        padding: 8px 16px 10px;
        border-bottom: 1px solid var(--border-subtle);
        flex-shrink: 0;
    }

    .fp-up-btn {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        height: 32px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        background: var(--bg-elevated);
        border: 1px solid var(--border-subtle);
        color: var(--text-primary);
        font-size: 12px;
        font-weight: 500;
        flex-shrink: 0;
    }

    .fp-up-btn:hover:not(:disabled) {
        border-color: var(--accent-color);
        color: var(--accent-color);
    }

    .fp-up-btn:disabled {
        opacity: 0.4;
        cursor: not-allowed;
    }

    .fp-current-path {
        flex: 1;
        min-width: 0;
        height: 32px;
        display: flex;
        align-items: center;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        background: var(--bg-primary);
        border: 1px solid var(--border-subtle);
        font-family: var(--font-mono);
        font-size: 11.5px;
        color: var(--text-secondary);
    }

    .fp-manual-toggle {
        width: 32px;
        height: 32px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-muted);
        border: 1px solid transparent;
        flex-shrink: 0;
    }

    .fp-manual-toggle:hover,
    .fp-manual-toggle.active {
        background: var(--bg-elevated);
        border-color: var(--border-subtle);
        color: var(--accent-color);
    }

    .fp-manual-form {
        display: flex;
        align-items: center;
        gap: 6px;
        padding: 8px 16px;
        background: var(--bg-side-pane);
        border-bottom: 1px solid var(--border-subtle);
        flex-shrink: 0;
    }

    .fp-manual-input {
        flex: 1;
        min-width: 0;
        height: 32px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        border: 1px solid var(--border-subtle);
        background: var(--bg-primary);
        color: var(--text-primary);
        font-family: var(--font-mono);
        font-size: 12px;
        outline: none;
    }

    .fp-manual-input:focus {
        border-color: var(--accent-color);
    }

    .fp-manual-btn {
        height: 32px;
        padding: 0 10px;
        border-radius: var(--radius-sm);
        background: var(--bg-elevated);
        border: 1px solid var(--border-subtle);
        color: var(--text-primary);
        font-size: 12px;
        font-weight: 500;
        flex-shrink: 0;
    }

    .fp-manual-btn.accent {
        background: var(--accent-soft);
        border-color: var(--accent-ring);
        color: var(--accent-color);
    }

    .fp-body {
        flex: 1;
        min-height: 180px;
        overflow-y: auto;
        padding: 8px 10px;
    }

    .fp-list {
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .fp-row {
        width: 100%;
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 9px 10px;
        border-radius: var(--radius-sm);
        color: var(--text-primary);
        font-size: 13.5px;
        text-align: left;
    }

    .fp-row:hover {
        background: var(--bg-hover);
    }

    .fp-row:active {
        background: var(--bg-active);
    }

    .fp-row :global(.fp-row-icon) {
        color: var(--accent-color);
        flex-shrink: 0;
    }

    .fp-row-name {
        flex: 1;
        min-width: 0;
    }

    .fp-row :global(.fp-row-chevron) {
        color: var(--text-muted);
        flex-shrink: 0;
    }

    .fp-state,
    .fp-error {
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 10px;
        padding: 36px 20px;
        text-align: center;
        color: var(--text-muted);
        font-size: 13px;
    }

    .fp-error p {
        color: var(--color-danger-text);
        margin: 0;
    }

    .fp-retry-btn {
        padding: 6px 12px;
        border-radius: var(--radius-sm);
        background: var(--bg-elevated);
        border: 1px solid var(--border-subtle);
        color: var(--text-primary);
        font-size: 12.5px;
    }

    .fp-footer {
        display: flex;
        align-items: center;
        justify-content: flex-end;
        gap: 8px;
        padding: 12px 16px;
        border-top: 1px solid var(--border-subtle);
        background: var(--bg-side-pane);
        flex-shrink: 0;
    }

    .fp-cancel-btn {
        height: 36px;
        padding: 0 14px;
        border-radius: var(--radius-sm);
        background: var(--bg-elevated);
        border: 1px solid var(--border-subtle);
        color: var(--text-secondary);
        font-size: 13px;
        font-weight: 500;
    }

    .fp-cancel-btn:hover {
        color: var(--text-primary);
        border-color: var(--border-strong);
    }

    .fp-select-btn {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 6px;
        height: 36px;
        padding: 0 16px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 13px;
        font-weight: 600;
    }

    .fp-select-btn:hover:not(:disabled) {
        background: var(--accent-color-hover);
    }

    .fp-select-btn:disabled {
        opacity: 0.45;
        cursor: not-allowed;
    }

    :global(.fp-spin) {
        animation: fp-spin 1s linear infinite;
    }

    @keyframes fp-spin {
        to {
            transform: rotate(360deg);
        }
    }

    @media (max-width: 768px) {
        .fp-backdrop {
            align-items: flex-end;
            padding: 0;
        }

        .fp-panel {
            max-width: 100%;
            max-height: 88dvh;
            border-radius: var(--radius-xl) var(--radius-xl) 0 0;
            border-left: none;
            border-right: none;
            border-bottom: none;
        }

        .fp-sheet-handle {
            display: block;
            width: 38px;
            height: 4px;
            border-radius: 999px;
            background: var(--border-strong);
            margin: 8px auto 0;
            flex-shrink: 0;
        }

        .fp-header {
            padding: 12px 16px 10px;
        }

        .fp-close-btn {
            width: 38px;
            height: 38px;
        }

        .fp-chip {
            min-height: 34px;
            padding: 6px 13px;
            font-size: 13px;
        }

        .fp-up-btn,
        .fp-current-path,
        .fp-manual-toggle {
            height: 38px;
        }

        .fp-row {
            min-height: 48px;
            padding: 10px 12px;
            font-size: 14.5px;
        }

        .fp-footer {
            padding: 12px 16px calc(12px + var(--safe-bottom));
        }

        .fp-cancel-btn,
        .fp-select-btn {
            height: 44px;
            font-size: 14px;
        }

        .fp-select-btn {
            flex: 1;
        }
    }
</style>
