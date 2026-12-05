<script lang="ts">
    import { DropdownMenu } from 'bits-ui';
    import { Check, Timer } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';
    import type { SleepTimerMode } from '../types';

    interface Props {
        side?: 'top' | 'bottom';
        variant?: 'bar' | 'topbar';
    }

    let { side = 'top', variant = 'bar' }: Props = $props();

    let sleepBadge = $derived(appStore.sleepTimerBadge);

    const sleepOptions: { mode: SleepTimerMode; label: string }[] = [
        { mode: 'off', label: 'Apagado' },
        { mode: '15', label: '15 min' },
        { mode: '30', label: '30 min' },
        { mode: '45', label: '45 min' },
        { mode: '60', label: '60 min' },
        { mode: 'track', label: 'Al terminar la canción' },
    ];
</script>

<DropdownMenu.Root>
    <DropdownMenu.Trigger
        class="sleep-timer-trigger {variant} {sleepBadge ? 'active' : ''}"
        aria-label="Temporizador"
    >
        <Timer size={variant === 'topbar' ? 18 : 16} />
        {#if sleepBadge}
            <span class="timer-badge tabular-num">{sleepBadge}</span>
        {/if}
    </DropdownMenu.Trigger>
    <DropdownMenu.Portal>
        <DropdownMenu.Content class="dafhi-menu-content" {side} sideOffset={8} align="end">
            <div class="menu-caption">Temporizador</div>
            {#each sleepOptions as opt (opt.mode)}
                <DropdownMenu.Item
                    class="dafhi-menu-item"
                    onSelect={() => appStore.setSleepTimer(opt.mode)}
                >
                    <span>{opt.label}</span>
                    {#if appStore.sleepTimerMode === opt.mode}
                        <Check size={13} />
                    {/if}
                </DropdownMenu.Item>
            {/each}
        </DropdownMenu.Content>
    </DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
    /* bits-ui renders the trigger element, so these classes cannot be scoped. */
    :global(.sleep-timer-trigger) {
        height: 32px;
        min-width: 32px;
        padding: 0 7px;
        border-radius: var(--radius-sm);
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 5px;
        color: var(--text-secondary);
        transition:
            color var(--dur-fast) var(--ease-out-quart),
            background-color var(--dur-fast) var(--ease-out-quart);
    }

    :global(.sleep-timer-trigger:hover) {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    :global(.sleep-timer-trigger.active) {
        color: var(--accent-text);
        background: var(--accent-soft);
    }

    :global(.sleep-timer-trigger.topbar) {
        height: 44px;
        min-height: 44px;
        padding: 0 12px;
        border-radius: 999px;
    }

    .timer-badge {
        font-size: 12px;
        font-weight: 600;
        line-height: 1;
    }

    .menu-caption {
        padding: 4px 10px 6px;
        font-size: 12px;
        font-weight: 500;
        color: var(--text-muted);
    }
</style>
