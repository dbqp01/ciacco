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
    let panelEl = $state<HTMLDivElement | null>(null);
    let restoreFocus: HTMLElement | null = null;

    $effect(() => {
        if (open) {
            restoreFocus =
                document.activeElement instanceof HTMLElement ? document.activeElement : null;
            panelEl?.focus();
        } else {
            restoreFocus?.focus();
            restoreFocus = null;
        }
    });

    function portalToBody(node: HTMLElement) {
        document.body.appendChild(node);
        return {
            destroy() {
                node.remove();
            },
        };
    }

    function trapTab(node: HTMLElement) {
        const onKeydown = (e: KeyboardEvent) => {
            if (e.key !== 'Tab') return;
            const items = Array.from(
                node.querySelectorAll<HTMLElement>(
                    'button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex="-1"])',
                ),
            ).filter((el) => el.getClientRects().length > 0);
            if (items.length === 0) {
                e.preventDefault();
                return;
            }
            const first = items[0];
            const last = items[items.length - 1];
            if (e.shiftKey && (document.activeElement === first || document.activeElement === node)) {
                e.preventDefault();
                last.focus();
            } else if (!e.shiftKey && document.activeElement === last) {
                e.preventDefault();
                first.focus();
            }
        };
        node.addEventListener('keydown', onKeydown);
        return { destroy: () => node.removeEventListener('keydown', onKeydown) };
    }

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

<svelte:window
    onkeydowncapture={(e) => {
        if (!open) return;
        if (e.key === 'Escape') {
            e.preventDefault();
            e.stopPropagation();
            onClose();
        }
    }}
/>

{#if open}
    <div
        class="fp-backdrop"
        use:portalToBody
        role="presentation"
        onclick={onClose}
    >
        <div
            class="fp-panel"
            bind:this={panelEl}
            use:trapTab
            role="dialog"
            aria-modal="true"
            aria-label="Elegir carpeta de música"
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
                        <h2>Elegir carpeta de música</h2>
                        <p class="fp-sub">Entra en cualquier carpeta y luego selecciónala abajo.</p>
                    </div>
                </div>
                <button
                    type="button"
                    class="fp-close-btn"
                    aria-label="Cerrar selector de carpetas"
                    onclick={onClose}
                >
                    <X size={16} />
                </button>
            </header>

            {#if listing && listing.quickPaths.length > 0}
                <div class="fp-quick-bar" aria-label="Ubicaciones rápidas">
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
                    title="Subir una carpeta"
                    aria-label="Subir una carpeta"
                    disabled={loading || !listing?.parentPath}
                    onclick={() => {
                        if (listing?.parentPath) {
                            void loadPath(listing.parentPath);
                        }
                    }}
                >
                    <CornerLeftUp size={15} />
                    <span>Subir</span>
                </button>

                <div class="fp-current-path" title={listing?.currentPath ?? ''}>
                    <span class="truncate">{listing?.currentPath ?? 'Cargando…'}</span>
                </div>

                <button
                    type="button"
                    class="fp-manual-toggle"
                    class:active={showManualInput}
                    title="Escribir la ruta manualmente"
                    aria-label="Escribir la ruta manualmente"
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
                        aria-label="Ruta de la carpeta"
                        placeholder="/storage/emulated/0/Syncthing/Music"
                        bind:value={manualPath}
                    />
                    <button
                        type="submit"
                        class="fp-manual-btn"
                        disabled={!manualPath.trim() || loading}
                    >
                        Ir
                    </button>
                    <button
                        type="button"
                        class="fp-manual-btn accent"
                        disabled={!manualPath.trim()}
                        onclick={handleSelectManual}
                    >
                        Usar
                    </button>
                </form>
            {/if}

            <div class="fp-body">
                {#if loading && !listing}
                    <div class="fp-state">
                        <LoaderCircle size={20} class="fp-spin" />
                        <span>Cargando carpetas…</span>
                    </div>
                {:else if errorMsg}
                    <div class="fp-error">
                        <p>{errorMsg}</p>
                        <button
                            type="button"
                            class="fp-retry-btn"
                            onclick={() => void loadPath()}
                        >
                            Volver al almacenamiento predeterminado
                        </button>
                    </div>
                {:else if listing && listing.entries.length === 0}
                    <div class="fp-state">
                        <Folder size={22} />
                        <span>No hay subcarpetas aquí. Toca "Seleccionar esta carpeta" abajo para usarla.</span>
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
                    Cancelar
                </button>
                <button
                    type="button"
                    class="fp-select-btn accent-transition"
                    disabled={!listing?.currentPath}
                    onclick={handleSelectCurrent}
                >
                    <Check size={15} />
                    <span>Seleccionar esta carpeta</span>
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
        animation: dp-scrim-in 160ms var(--ease-out-quart) both;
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
        animation: dp-fade-scale-in 200ms var(--ease-out-quart) both;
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
        color: var(--accent-text);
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
        color: var(--accent-text);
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
        border-color: var(--accent-text);
        color: var(--accent-text);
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
        color: var(--accent-text);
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
        border-color: var(--accent-text);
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
        color: var(--accent-text);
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
        color: var(--accent-text);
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
            animation: dp-sheet-up 220ms var(--ease-out-quart) both;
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
            width: 44px;
            height: 44px;
        }

        .fp-chip {
            min-height: 44px;
            padding: 8px 14px;
            font-size: 13px;
        }

        .fp-up-btn,
        .fp-current-path {
            height: 44px;
        }

        .fp-manual-toggle {
            width: 44px;
            height: 44px;
        }

        .fp-manual-input,
        .fp-manual-btn {
            height: 44px;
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
