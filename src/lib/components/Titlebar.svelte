<script lang="ts">
    import { Minus, Moon, Music2, Search, Square, Sun, X } from 'lucide-svelte';
    import { closeWindow, minimizeWindow, toggleMaximizeWindow } from '../api';
    import { appStore } from '../stores/app.svelte';

    let searchInput = $state<HTMLInputElement | null>(null);

    function handleKeydown(e: KeyboardEvent) {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
            e.preventDefault();
            searchInput?.focus();
            searchInput?.select();
        }
    }
</script>

<svelte:window onkeydown={handleKeydown} />

<header class="titlebar" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region>
        <div class="logo accent-transition">
            <Music2 size={16} />
        </div>
        <span class="title">Dopamine</span>
    </div>

    <div class="search-wrap">
        <Search size={14} class="search-icon" />
        <input
            bind:this={searchInput}
            type="text"
            class="search-input"
            placeholder="Search albums, artists, tracks… (Ctrl+K)"
            value={appStore.searchQuery}
            oninput={(e) => {
                appStore.searchQuery = e.currentTarget.value;
            }}
        />
        {#if appStore.searchQuery}
            <button
                class="clear-btn"
                title="Clear search"
                aria-label="Clear search"
                onclick={() => {
                    appStore.searchQuery = '';
                    searchInput?.focus();
                }}
            >
                <X size={13} />
            </button>
        {/if}
    </div>

    <div class="actions">
        <button
            class="icon-btn"
            title={appStore.effectiveTheme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
            aria-label="Toggle theme"
            onclick={() => appStore.toggleTheme()}
        >
            {#if appStore.effectiveTheme === 'dark'}
                <Sun size={15} />
            {:else}
                <Moon size={15} />
            {/if}
        </button>

        <div class="win-controls">
            <button
                class="win-btn"
                title="Minimize"
                aria-label="Minimize window"
                onclick={() => void minimizeWindow()}
            >
                <Minus size={14} />
            </button>
            <button
                class="win-btn"
                title="Maximize / Restore"
                aria-label="Maximize or restore window"
                onclick={() => void toggleMaximizeWindow()}
            >
                <Square size={12} />
            </button>
            <button
                class="win-btn close"
                title="Close"
                aria-label="Close window"
                onclick={() => void closeWindow()}
            >
                <X size={15} />
            </button>
        </div>
    </div>
</header>

<style>
    .titlebar {
        height: 46px;
        display: grid;
        grid-template-columns: 210px minmax(220px, 440px) 1fr;
        align-items: center;
        padding: 0 8px 0 14px;
        background: var(--bg-secondary);
        border-bottom: 1px solid var(--border-subtle);
        gap: 12px;
        flex-shrink: 0;
    }

    .brand {
        display: flex;
        align-items: center;
        gap: 10px;
    }

    .logo {
        width: 26px;
        height: 26px;
        border-radius: 7px;
        display: grid;
        place-items: center;
        background: var(--accent-color);
        color: #fff;
        box-shadow: 0 2px 10px var(--accent-color-muted);
    }

    .title {
        font-size: 14px;
        font-weight: 600;
        letter-spacing: -0.02em;
    }

    .search-wrap {
        position: relative;
        display: flex;
        align-items: center;
        width: 100%;
    }

    .search-wrap :global(.search-icon) {
        position: absolute;
        left: 10px;
        color: var(--text-muted);
        pointer-events: none;
    }

    .search-input {
        width: 100%;
        height: 30px;
        padding: 0 28px 0 32px;
        border-radius: 999px;
        border: 1px solid var(--border-subtle);
        background: var(--bg-primary);
        color: var(--text-primary);
        font-size: 12.5px;
        outline: none;
        transition:
            border-color 180ms ease,
            box-shadow 180ms ease;
    }

    .search-input:focus {
        border-color: var(--accent-color);
        box-shadow: 0 0 0 2px var(--accent-color-muted);
    }

    .search-input::placeholder {
        color: var(--text-muted);
    }

    .clear-btn {
        position: absolute;
        right: 6px;
        width: 20px;
        height: 20px;
        border-radius: 50%;
        display: grid;
        place-items: center;
        color: var(--text-muted);
    }

    .clear-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .actions {
        display: flex;
        align-items: center;
        justify-content: flex-end;
        gap: 6px;
    }

    .icon-btn {
        width: 30px;
        height: 30px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .icon-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .win-controls {
        display: flex;
        align-items: center;
        gap: 2px;
        margin-left: 4px;
    }

    .win-btn {
        width: 34px;
        height: 30px;
        border-radius: var(--radius-sm);
        display: grid;
        place-items: center;
        color: var(--text-secondary);
    }

    .win-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .win-btn.close:hover {
        background: #e5484d;
        color: #ffffff;
    }
</style>
