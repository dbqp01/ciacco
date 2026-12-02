<script lang="ts">
    import { Music } from 'lucide-svelte';

    let theme = $state<'dark' | 'light'>('dark');

    function toggleTheme() {
        theme = theme === 'dark' ? 'light' : 'dark';
        document.documentElement.dataset.theme = theme;
    }
</script>

<main class="shell">
    <div class="hero">
        <div class="badge">
            <Music size={28} />
        </div>
        <h1>Dopamine</h1>
        <p>Tauri 2 + Rust + Svelte 5 workspace scaffold ready.</p>
        <button class="theme-btn" onclick={toggleTheme}>
            Switch to {theme === 'dark' ? 'light' : 'dark'} theme
        </button>
    </div>
</main>

<style>
    .shell {
        display: grid;
        place-items: center;
        width: 100%;
        height: 100%;
        background: var(--bg-primary);
    }

    .hero {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 12px;
        padding: 32px 40px;
        border-radius: var(--radius-lg);
        background: var(--bg-secondary);
        border: 1px solid var(--border-subtle);
        box-shadow: var(--shadow-md);
        text-align: center;
    }

    .badge {
        display: grid;
        place-items: center;
        width: 56px;
        height: 56px;
        border-radius: var(--radius-md);
        background: var(--accent-color-muted);
        color: var(--accent-color);
    }

    h1 {
        font-size: 24px;
        font-weight: 600;
        letter-spacing: -0.02em;
    }

    p {
        color: var(--text-secondary);
        font-size: 14px;
    }

    .theme-btn {
        margin-top: 8px;
        padding: 8px 16px;
        border-radius: var(--radius-sm);
        background: var(--accent-color);
        color: #fff;
        font-weight: 500;
    }

    .theme-btn:hover {
        background: var(--accent-color-hover);
    }
</style>
