<script lang="ts">
    import { DropdownMenu } from 'bits-ui';
    import { Timer } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';
    import SleepTimerPanel from './SleepTimerPanel.svelte';

    interface Props {
        side?: 'top' | 'bottom';
        variant?: 'bar' | 'topbar';
    }

    let { side = 'top', variant = 'bar' }: Props = $props();

    let open = $state(false);
    let sleepBadge = $derived(appStore.sleepTimerBadge);
</script>

<DropdownMenu.Root bind:open>
    <DropdownMenu.Trigger
        class="sleep-timer-trigger {variant} {sleepBadge ? 'active' : ''}"
        aria-label="Temporizador"
        title="Temporizador"
    >
        <Timer size={variant === 'topbar' ? 18 : 17} />
        {#if sleepBadge}
            <span class="timer-badge tabular-num">{sleepBadge}</span>
        {/if}
    </DropdownMenu.Trigger>
    <DropdownMenu.Portal>
        <DropdownMenu.Content class="ciacco-menu-content sleep-popover" {side} sideOffset={10} align="end">
            <div class="sp-head">
                <span class="sp-title">Temporizador</span>
                {#if sleepBadge}
                    <span class="sp-live tabular-num">{sleepBadge}</span>
                {/if}
            </div>
            {#if open}
                <SleepTimerPanel variant="compact" onClose={() => (open = false)} />
            {/if}
        </DropdownMenu.Content>
    </DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
    /* bits-ui renders the trigger & popover elements, so these classes are global. */
    :global(.sleep-timer-trigger) {
        height: 36px;
        min-width: 36px;
        padding: 0 8px;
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

    :global(.sleep-popover) {
        width: 248px;
        padding: 14px;
        background: var(--bg-primary);
        border: 1px solid var(--border-strong);
        border-radius: var(--radius-lg);
        display: flex;
        flex-direction: column;
        gap: 12px;
    }

    .sp-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
    }

    .sp-title {
        font-size: 12px;
        font-weight: 600;
        color: var(--text-muted);
        text-transform: uppercase;
        letter-spacing: 0.06em;
    }

    .sp-live {
        font-size: 11.5px;
        font-weight: 600;
        color: var(--accent-text);
        background: var(--accent-soft);
        padding: 2px 7px;
        border-radius: 999px;
    }
</style>
