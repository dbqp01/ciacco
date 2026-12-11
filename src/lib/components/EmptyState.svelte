<script lang="ts">
    import { FolderPlus } from 'lucide-svelte';
    import type { Snippet } from 'svelte';
    import BrandMark from './BrandMark.svelte';

    let {
        icon,
        title,
        description = '',
        onaction,
    }: {
        icon?: Snippet;
        title: string;
        description?: string;
        onaction: () => void;
    } = $props();
</script>

<div class="empty-state">
    <span class="empty-icon" aria-hidden="true">
        {#if icon}
            {@render icon()}
        {:else}
            <BrandMark size={36} />
        {/if}
    </span>
    <p class="empty-title">{title}</p>
    {#if description}
        <p class="empty-desc">{description}</p>
    {/if}
    <button class="empty-cta accent-transition" onclick={onaction}>
        <FolderPlus size={15} />
        <span>Agregar carpeta de música</span>
    </button>
</div>

<style>
    .empty-state {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        padding: 32px;
        text-align: center;
    }

    /* The first-run moment gets one small ceremony; it may replay per visit. */
    .empty-icon {
        display: grid;
        place-items: center;
        color: var(--text-muted);
        animation: dp-cover-fade var(--dur-med) var(--ease-out-quart) both;
    }

    .empty-title {
        font-size: 16px;
        font-weight: 600;
        color: var(--text-primary);
        text-wrap: balance;
        animation: dp-view-enter var(--dur-med) var(--ease-out-quart) 40ms both;
    }

    .empty-desc {
        max-width: 320px;
        font-size: 12.5px;
        color: var(--text-secondary);
        text-wrap: pretty;
        animation: dp-view-enter var(--dur-med) var(--ease-out-quart) 70ms both;
    }

    .empty-cta {
        margin-top: 6px;
        animation: dp-view-enter var(--dur-med) var(--ease-out-quart) 100ms both;
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 7px 14px;
        border-radius: 999px;
        background: var(--accent-color);
        color: var(--color-on-accent);
        font-size: 12.5px;
        font-weight: 600;
        white-space: nowrap;
    }

    .empty-cta:hover {
        background: var(--accent-color-hover);
    }

    @media (max-width: 768px) {
        .empty-cta {
            min-height: 44px;
            padding: 10px 18px;
        }
    }
</style>
