<script lang="ts">
    let {
        size = 24,
        class: className = '',
    }: {
        size?: number;
        class?: string;
    } = $props();
</script>

<svg
    class={className}
    viewBox="0 0 24 24"
    width={size}
    height={size}
    fill="none"
    aria-hidden="true"
>
    <path
        d="M17.8 6.2A8.2 8.2 0 1 0 17.8 17.8"
        stroke="currentColor"
        stroke-width="2.6"
        stroke-linecap="round"
    />
    <path
        d="M15.25 8.75A4.6 4.6 0 1 0 15.25 15.25"
        stroke="currentColor"
        stroke-width="2.2"
        stroke-linecap="round"
    />
    <circle cx="12" cy="12" r="1.8" fill="currentColor" />
</svg>
