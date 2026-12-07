<script lang="ts">
    import { Keyboard, X } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';

    let panelEl = $state<HTMLDivElement | null>(null);
    let restoreFocus: HTMLElement | null = null;

    $effect(() => {
        if (appStore.shortcutsModalOpen) {
            restoreFocus =
                document.activeElement instanceof HTMLElement ? document.activeElement : null;
            panelEl?.focus();
        } else {
            restoreFocus?.focus();
            restoreFocus = null;
        }
    });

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

    const shortcutGroups = [
        {
            title: 'Reproducción',
            items: [
                { keys: ['Espacio'], desc: 'Reproducir / Pausar' },
                { keys: ['Ctrl', '→'], desc: 'Siguiente canción' },
                { keys: ['Ctrl', '←'], desc: 'Canción anterior' },
                { keys: ['Shift', '→'], desc: 'Adelantar 10 segundos' },
                { keys: ['Shift', '←'], desc: 'Retroceder 10 segundos' },
                { keys: ['M'], desc: 'Silenciar / Activar sonido' },
            ],
        },
        {
            title: 'Vistas y herramientas',
            items: [
                { keys: ['F'], desc: 'Mostrar u ocultar reproducción actual' },
                { keys: ['L'], desc: 'Abrir letra' },
                { keys: ['E'], desc: 'Mostrar u ocultar ecualizador' },
                { keys: ['Ctrl', 'K'], desc: 'Buscar en la biblioteca' },
                { keys: ['?'], desc: 'Mostrar atajos de teclado' },
                { keys: ['Esc'], desc: 'Cerrar ventana, panel o reproducción actual' },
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
            bind:this={panelEl}
            use:trapTab
            role="dialog"
            aria-modal="true"
            aria-label="Atajos de teclado"
            tabindex="-1"
            onclick={(e) => e.stopPropagation()}
            onkeydown={(e) => {
                if (e.key === 'Escape') {
                    e.preventDefault();
                    e.stopPropagation();
                    appStore.shortcutsModalOpen = false;
                }
            }}
        >
            <header class="sc-header">
                <div class="sc-title">
                    <Keyboard size={17} class="sc-glyph" />
                    <h2>Atajos de teclado</h2>
                </div>
                <button
                    class="close-btn"
                    aria-label="Cerrar atajos"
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
        background: var(--overlay-scrim);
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
        color: var(--accent-text);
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
        font-size: 12px;
        font-weight: 600;
        color: var(--text-secondary);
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
        font-size: 11px;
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
