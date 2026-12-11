<script lang="ts">
    import { onDestroy, onMount } from 'svelte';
    import {
        AlertTriangle,
        Check,
        Download,
        HardDrive,
        RefreshCw,
        Trash2,
        Wifi,
        Zap,
    } from 'lucide-svelte';
    import { appStore } from '../stores/app.svelte';
    import type { LocalSyncPlan } from '../types';

    const engines: {
        id: LocalSyncPlan;
        name: string;
        profile: string;
        purpose: string;
        specs: string;
    }[] = [
        {
            id: 'lite',
            name: 'Lite',
            profile: 'Móvil · CPU',
            purpose: 'Alinea una letra que ya existe.',
            specs: 'wav2vec2 int8 · ~380 MB',
        },
        {
            id: 'basic',
            name: 'Turbo',
            profile: 'Escritorio · GPU opcional',
            purpose: 'Escribe la letra y la alinea.',
            specs: 'Whisper turbo + wav2vec2 · ~1 GB',
        },
        {
            id: 'medium',
            name: 'Studio',
            profile: 'Escritorio potente · NVIDIA 4 GB',
            purpose: 'Máxima precisión al escribir desde el audio.',
            specs: 'Whisper large-v3 + wav2vec2 · ~2 GB',
        },
        {
            id: 'auto',
            name: 'Smart',
            profile: 'Automático',
            purpose: 'Alinea si hay letra; crea con Whisper si falta.',
            specs: 'Lite · Turbo · Studio si hace falta',
        },
    ];

    let removeArmed = $state(false);
    let libraryArmed = $state(false);
    let removeTimer: ReturnType<typeof setTimeout> | null = null;
    let libraryTimer: ReturnType<typeof setTimeout> | null = null;

    const status = $derived(appStore.localAlignStatus);
    const ready = $derived(status?.ready ?? false);
    const busy = $derived(status?.state === 'downloading' || status?.state === 'extracting');
    const supported = $derived(status?.supported ?? true);
    const error = $derived(status?.error ?? null);
    const job = $derived(appStore.syncJob);
    const plan = $derived(appStore.settings.localSyncPlan);
    const libraryCount = $derived(appStore.tracks.length);
    const mediumReady = $derived(status?.mediumSupported ?? false);

    const activeName = $derived(
        engines.find((engine) => engine.id === plan)?.name ?? 'Lite',
    );

    const percent = $derived.by(() => {
        if (!status?.totalBytes) return null;
        return Math.max(
            0,
            Math.min(100, Math.round((status.downloadedBytes / status.totalBytes) * 100)),
        );
    });

    const jobPercent = $derived.by(() => {
        if (!job || job.total === 0) return 0;
        return Math.round((job.done / job.total) * 100);
    });

    const stateLabel = $derived.by(() => {
        if (!supported) return 'Solo disponible en Windows';
        switch (status?.state) {
            case 'downloading':
                return 'Descargando motor';
            case 'extracting':
                return 'Instalando motor';
            case 'error':
                return 'La instalación falló';
            case 'ready':
                return 'Motor listo';
            default:
                return ready ? 'Motor listo' : 'Motor sin instalar';
        }
    });

    const disk = $derived.by(() => {
        switch (plan) {
            case 'medium':
                return '~2.8 GB (large-v3 + wav2vec2 + CUDA)';
            case 'basic':
                return status?.whisperBackend === 'cuda'
                    ? '~2.2 GB (turbo + wav2vec2 + CUDA)'
                    : '~1 GB (turbo + wav2vec2)';
            case 'auto':
                return mediumReady
                    ? '~2.8 GB (turbo + large-v3 + wav2vec2 + CUDA)'
                    : status?.whisperBackend === 'cuda'
                      ? '~2.2 GB (turbo + wav2vec2 + CUDA)'
                      : '~1 GB (turbo + wav2vec2)';
            default:
                return '~380 MB';
        }
    });

    const installCopy = $derived.by(() => {
        if (plan === 'medium') {
            return 'Whisper large-v3, wav2vec2 y ONNX Runtime están instalados. Solo se usan al crear o alinear letras.';
        }
        if (plan === 'basic') {
            return status?.whisperBackend === 'cuda'
                ? 'Whisper turbo, wav2vec2, CUDA y ONNX Runtime están instalados. Todo se ejecuta en tu equipo, sin subir el audio.'
                : 'Whisper turbo, wav2vec2 y ONNX Runtime están instalados. Todo se ejecuta en tu equipo, sin subir el audio.';
        }
        if (plan === 'auto') {
            return mediumReady
                ? 'Lite, Turbo y Studio están instalados. Smart alinea una letra existente con Lite y crea la letra con Whisper cuando falta.'
                : 'Lite y Turbo están instalados. Smart alinea una letra existente con Lite; sin GPU NVIDIA de 4 GB no puede crear con Studio.';
        }
        return 'El modelo wav2vec2 y ONNX Runtime están instalados. Todo se ejecuta en tu equipo, sin subir el audio.';
    });

    const downloadCopy = $derived.by(() => {
        if (plan === 'medium') {
            return 'Descarga ~2.3 GB la primera vez (~2.8 GB en disco): large-v3, wav2vec2, el runtime CUDA y ONNX Runtime. Después funciona sin conexión.';
        }
        if (plan === 'basic') {
            return status?.whisperBackend === 'cuda'
                ? 'Descarga ~1.8 GB la primera vez (~2.2 GB en disco): Whisper turbo, wav2vec2, CUDA y ONNX Runtime. Después funciona sin conexión.'
                : 'Descarga ~1 GB la primera vez: Whisper turbo, wav2vec2 y ONNX Runtime. Después funciona sin conexión.';
        }
        if (plan === 'auto') {
            return mediumReady
                ? 'Descarga Lite, Turbo y Studio (~2.3 GB); Smart baja large-v3 aparte si una canción lo necesita. Después funciona sin conexión.'
                : 'Descarga Lite y Turbo (~1 GB). Sin GPU NVIDIA de 4 GB no descarga Studio. Después funciona sin conexión.';
        }
        return 'Descarga ~378 MB la primera vez (~380 MB en disco): wav2vec2 int8 y ONNX Runtime. Después funciona sin conexión.';
    });

    function formatBytes(bytes: number): string {
        if (!Number.isFinite(bytes) || bytes <= 0) return '0 MB';
        const mb = bytes / (1024 * 1024);
        return mb >= 1024 ? `${(mb / 1024).toFixed(1)} GB` : `${Math.round(mb)} MB`;
    }

    async function selectEngine(id: LocalSyncPlan) {
        if (!supported || id === plan || busy) return;
        if (id === 'medium' && !mediumReady) {
            appStore.showToast('Studio necesita una GPU NVIDIA dedicada de 4 GB o más');
            return;
        }
        await appStore.updateSettings({ localSyncPlan: id });
        void appStore.refreshLocalAlignStatus();
    }

    function toggleRepair() {
        void appStore.updateSettings({
            localLyricsRepair: !appStore.settings.localLyricsRepair,
        });
    }

    function armRemove() {
        if (removeTimer) clearTimeout(removeTimer);
        if (removeArmed) {
            removeArmed = false;
            removeTimer = null;
            void appStore.removeLocalAlignModel();
            return;
        }
        removeArmed = true;
        removeTimer = setTimeout(() => {
            removeArmed = false;
            removeTimer = null;
        }, 5000);
    }

    function startLibrary() {
        if (job?.running || libraryCount === 0) return;
        if (libraryTimer) clearTimeout(libraryTimer);
        if (!libraryArmed) {
            libraryArmed = true;
            libraryTimer = setTimeout(() => {
                libraryArmed = false;
                libraryTimer = null;
            }, 5000);
            return;
        }
        libraryArmed = false;
        libraryTimer = null;
        void appStore.startLibrarySync();
    }

    function downloadModel() {
        void appStore.prepareLocalAlignModel();
    }

    function cancelDownload() {
        void appStore.cancelLocalAlignDownload();
    }

    onMount(() => {
        void appStore.refreshLocalAlignStatus();
        const timer = setInterval(() => {
            const state = appStore.localAlignStatus?.state;
            if (state === 'downloading' || state === 'extracting') {
                void appStore.refreshLocalAlignStatus();
            }
        }, 700);
        return () => clearInterval(timer);
    });

    onDestroy(() => {
        if (removeTimer) clearTimeout(removeTimer);
        if (libraryTimer) clearTimeout(libraryTimer);
    });
</script>

<section class="sync-view">
    <div class="sync-inner">
        <header class="sync-head">
            <div>
                <p class="eyebrow">Motor local</p>
                <h1>Letras a tiempo</h1>
                <p class="lede">
                    Alinea una letra que ya existe o créala desde el audio. Todo corre dentro
                    de la app, sin Python ni ffmpeg.
                </p>
            </div>
            <div class="engine-pill" class:ready class:busy aria-live="polite">
                <span class="engine-dot"></span>
                {#if busy}
                    Instalando
                {:else if ready}
                    {stateLabel}
                {:else}
                    Sin instalar
                {/if}
            </div>
        </header>

        {#if !supported}
            <div class="notice" role="status">
                <AlertTriangle size={17} />
                <div>
                    <strong>El motor de letras solo está disponible en Windows por ahora.</strong>
                    <p>En otros sistemas puedes seguir usando el pipeline externo del proyecto.</p>
                </div>
            </div>
        {/if}

        <section class="group">
            <div class="group-head">
                <h2>Nivel activo</h2>
                <p>El nivel decide qué ofrece el menú «Letras» de cada canción.</p>
            </div>
            <div class="surface engine-list" role="radiogroup" aria-label="Motor de letra">
                {#each engines as engine (engine.id)}
                    {@const active = plan === engine.id}
                    {@const locked = engine.id === 'medium' && !mediumReady}
                    <button
                        type="button"
                        class="engine-option"
                        class:active
                        class:locked
                        role="radio"
                        aria-checked={active}
                        disabled={busy || locked || !supported}
                        onclick={() => selectEngine(engine.id)}
                    >
                        <span class="radio" class:checked={active} aria-hidden="true"></span>
                        <span class="engine-main">
                            <span class="engine-title">
                                {engine.name}
                                <span class="engine-profile">{engine.profile}</span>
                            </span>
                            <span class="engine-purpose">{engine.purpose}</span>
                            <span class="engine-specs">{engine.specs}</span>
                        </span>
                        <span class="engine-state">
                            {#if active}
                                <Check size={14} />
                                Activo
                            {:else if locked}
                                Requiere GPU
                            {:else}
                                Usar
                            {/if}
                        </span>
                    </button>
                {/each}
            </div>
            <p class="engine-note">
                La separación de voz para mezclas muy densas sigue en desarrollo.
            </p>
        </section>

        <section class="group">
            <div class="group-head">
                <h2>Motor e instalación</h2>
                <p>{activeName} · {disk} en disco</p>
            </div>
            <div class="surface engine">
                <div class="engine-row">
                    <div class="engine-copy">
                        <div class="state-line">
                            <span
                                class="state-dot"
                                class:ok={ready}
                                class:busy={busy}
                                class:error={status?.state === 'error'}
                            ></span>
                            <span>{stateLabel}</span>
                        </div>
                        <p class="engine-hint">
                            {#if !supported}
                                Esta función se activará en una versión para tu sistema.
                            {:else if busy}
                                La app está descargando y verificando el motor. Puedes seguir usando
                                Ciacco mientras termina.
                            {:else if status?.state === 'error'}
                                Revisa el mensaje y vuelve a intentarlo. La descarga se puede
                                reanudar desde cero sin dejar archivos a medias.
                            {:else if ready}
                                {installCopy}
                            {:else}
                                {downloadCopy}
                            {/if}
                        </p>
                    </div>
                    {#if supported}
                        {#if busy}
                            <button type="button" class="action secondary" onclick={cancelDownload}>
                                Cancelar
                            </button>
                        {:else if ready}
                            <button
                                type="button"
                                class="action secondary"
                                class:danger={removeArmed}
                                disabled={!!appStore.lyricsAligningPath || !!job?.running}
                                title={appStore.lyricsAligningPath || job?.running
                                    ? 'Espera a que termine el análisis en curso'
                                    : undefined}
                                onclick={armRemove}
                            >
                                <Trash2 size={15} />
                                {removeArmed ? '¿Borrar el modelo?' : 'Borrar modelo'}
                            </button>
                        {:else}
                            <button type="button" class="action primary" onclick={downloadModel}>
                                <Download size={15} />
                                Descargar motor
                            </button>
                        {/if}
                    {/if}
                </div>

                {#if busy}
                    <div class="progress-wrap">
                        <div
                            class="progress-track"
                            role="progressbar"
                            aria-label="Progreso de instalación del motor local"
                            aria-valuemin={0}
                            aria-valuemax={100}
                            aria-valuenow={percent ?? undefined}
                        >
                            <div
                                class="progress-fill"
                                class:indeterminate={percent === null}
                                style:transform={percent !== null
                                    ? `scaleX(${percent / 100})`
                                    : undefined}
                            ></div>
                        </div>
                        <span class="progress-meta tabular-num" aria-live="polite">
                            {#if percent !== null}
                                {percent}% · {formatBytes(status?.downloadedBytes ?? 0)} de
                                {formatBytes(status?.totalBytes ?? 0)}
                            {:else if (status?.downloadedBytes ?? 0) > 0}
                                {formatBytes(status?.downloadedBytes ?? 0)} descargados
                            {:else}
                                Preparando descarga…
                            {/if}
                        </span>
                    </div>
                {/if}

                {#if error && supported}
                    <p class="error-line" role="alert">{error}</p>
                {/if}

                <div class="gpu">
                    <Zap size={15} />
                    <div>
                        {#if status?.gpuName}
                            <strong>{status.gpuName}</strong>
                            <span class="gpu-meta">
                                {formatBytes(status.gpuVramBytes)}
                                {#if status.gpuCuda}· CUDA{/if}
                            </span>
                            <p>
                                {status.whisperBackend === 'cuda'
                                    ? 'Whisper usa la GPU. wav2vec2 alinea los tiempos en CPU.'
                                    : 'La GPU no es compatible con el runtime CUDA; Whisper usará CPU.'}
                            </p>
                        {:else}
                            <strong>Sin GPU dedicada</strong>
                            <p>Whisper usará CPU. wav2vec2 siempre usa CPU.</p>
                        {/if}
                    </div>
                </div>

                <div class="engine-foot">
                    <span>Windows 10/11 · 64 bits · sin dependencias externas</span>
                    {#if (status?.freeDiskBytes ?? 0) > 0}
                        <span class="tabular-num">
                            {formatBytes(status?.freeDiskBytes ?? 0)} libres
                        </span>
                    {/if}
                </div>
            </div>
        </section>

        <div class="two-col">
            <section class="group">
                <div class="group-head">
                    <h2>Reparación</h2>
                    <p>Solo cuando la primera pasada no alcanza.</p>
                </div>
                <div class="surface behavior">
                    <button
                        type="button"
                        class="switch-row"
                        role="switch"
                        aria-checked={appStore.settings.localLyricsRepair}
                        onclick={toggleRepair}
                    >
                        <span class="switch-copy">
                            <strong>Reparar si hay pocas coincidencias</strong>
                            <small>
                                Si la primera pasada ancla menos de la mitad de las palabras, una
                                segunda pasada realinea el mismo texto sin usar los tiempos del
                                archivo .lrc. Tarda más, pero rescata letras con tiempos malos.
                            </small>
                        </span>
                        <span
                            class="switch"
                            class:on={appStore.settings.localLyricsRepair}
                            aria-hidden="true"
                        >
                            <span class="knob"></span>
                        </span>
                    </button>
                </div>
            </section>

            <section class="group">
                <div class="group-head">
                    <h2>Biblioteca</h2>
                    <p>Una canción a la vez, sin bloquear la reproducción.</p>
                </div>
                <div class="surface library">
                    {#if job?.running}
                        <div class="library-head">
                            <div>
                                <span class="library-count tabular-num">
                                    {job.done} / {job.total}
                                </span>
                                <p class="library-current" title={job.current ?? ''}>
                                    {job.cancelled
                                        ? 'Cancelando después de esta canción…'
                                        : (job.current ?? 'Preparando…')}
                                </p>
                            </div>
                            <button
                                type="button"
                                class="action secondary"
                                disabled={job.cancelled}
                                onclick={() => appStore.cancelLibrarySync()}
                            >
                                {job.cancelled ? 'Cancelando…' : 'Detener'}
                            </button>
                        </div>
                        <div
                            class="progress-track"
                            role="progressbar"
                            aria-label="Progreso de la biblioteca"
                            aria-valuemin={0}
                            aria-valuemax={100}
                            aria-valuenow={jobPercent}
                        >
                            <div
                                class="progress-fill"
                                style:transform={`scaleX(${jobPercent / 100})`}
                            ></div>
                        </div>
                        <div class="job-stats tabular-num">
                            <span>{job.created} creadas</span>
                            <span>{job.skipped} omitidas</span>
                            <span class:bad={job.failed > 0}>{job.failed} fallos</span>
                        </div>
                    {:else}
                        <p class="library-copy">
                            Recorre la biblioteca canción por canción y se detiene cuando tú
                            quieras. Puede tardar horas.
                        </p>
                        <p class="library-note">
                            {#if plan === 'lite'}
                                Lite omite las canciones sin letra. Turbo y Studio la crean
                                desde el audio.
                            {:else}
                                {activeName} también crea la letra de las canciones que no tienen
                                ninguna.
                            {/if}
                        </p>
                        <button
                            type="button"
                            class="action primary wide"
                            class:armed={libraryArmed}
                            disabled={libraryCount === 0 || !supported}
                            onclick={startLibrary}
                        >
                            <RefreshCw size={15} />
                            {#if libraryCount === 0}
                                La biblioteca está vacía
                            {:else if libraryArmed}
                                Confirmar análisis de {libraryCount} canciones
                            {:else}
                                Analizar toda la biblioteca ({libraryCount})
                            {/if}
                        </button>
                        {#if libraryArmed}
                            <p class="library-note armed-note">
                                Pulsa otra vez para empezar. Se procesarán {libraryCount} canciones.
                            </p>
                        {/if}
                    {/if}
                </div>
            </section>
        </div>

        <section class="group">
            <div class="group-head">
                <h2>Requisitos</h2>
            </div>
            <div class="surface facts">
                <div class="fact">
                    <HardDrive size={15} />
                    <span class="fact-label">Disco</span>
                    <span class="fact-value">{disk}. Se puede borrar desde aquí.</span>
                </div>
                <div class="fact">
                    <Zap size={15} />
                    <span class="fact-label">GPU</span>
                    <span class="fact-value">
                        Lite usa CPU. En Turbo/Studio, wav2vec2 usa CPU y Whisper puede usar
                        CUDA con una NVIDIA dedicada; Studio pide 4 GB.
                    </span>
                </div>
                <div class="fact">
                    <Wifi size={15} />
                    <span class="fact-label">Red</span>
                    <span class="fact-value">Solo la primera descarga; después funciona sin conexión.</span>
                </div>
                <div class="fact">
                    <Check size={15} />
                    <span class="fact-label">Dependencias</span>
                    <span class="fact-value">Ninguna. No requiere Python, ffmpeg ni permisos de administrador.</span>
                </div>
            </div>
        </section>
    </div>
</section>

<style>
    .sync-view {
        height: 100%;
        width: 100%;
        min-width: 0;
        overflow-y: auto;
        overflow-x: clip;
        padding: 24px 28px 48px;
        background: transparent;
    }

    .sync-inner {
        max-width: 820px;
        margin: 0 auto;
        display: flex;
        flex-direction: column;
        gap: 24px;
    }

    .sync-head {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: 24px;
    }

    .eyebrow {
        font-size: 11.5px;
        font-weight: 500;
        letter-spacing: 0.08em;
        text-transform: uppercase;
        color: var(--text-muted);
        margin-bottom: 4px;
    }

    h1 {
        font-size: 23px;
        font-weight: 600;
        letter-spacing: -0.01em;
    }

    .lede {
        max-width: 520px;
        margin-top: 5px;
        font-size: 13px;
        line-height: 1.55;
        color: var(--text-secondary);
    }

    .engine-pill {
        flex: 0 0 auto;
        display: inline-flex;
        align-items: center;
        gap: 7px;
        padding: 5px 10px;
        border-radius: 999px;
        font-size: 11.5px;
        color: var(--text-secondary);
        background: var(--bg-elevated);
        box-shadow: inset 0 0 0 1px var(--border-subtle);
    }

    .engine-pill.ready {
        color: #10b981;
    }

    .engine-pill.busy {
        color: var(--text-primary);
    }

    .engine-dot {
        width: 6px;
        height: 6px;
        border-radius: 50%;
        background: var(--text-muted);
    }

    .engine-pill.ready .engine-dot {
        background: #10b981;
    }

    .engine-pill.busy .engine-dot {
        background: var(--accent-color);
        animation: pulse 1.2s ease-in-out infinite;
    }

    .notice {
        display: flex;
        gap: 12px;
        padding: 14px 16px;
        border-radius: var(--radius-lg);
        background: color-mix(in srgb, #f59e0b 12%, var(--bg-elevated));
        color: var(--text-primary);
        box-shadow: inset 0 0 0 1px color-mix(in srgb, #f59e0b 28%, transparent);
    }

    .notice p {
        margin-top: 3px;
        font-size: 12.5px;
        color: var(--text-secondary);
    }

    .group {
        display: flex;
        flex-direction: column;
        gap: 8px;
        min-width: 0;
    }

    .group-head {
        padding: 0 3px;
    }

    .group-head h2 {
        font-size: 13.5px;
        font-weight: 600;
    }

    .group-head p {
        margin-top: 2px;
        font-size: 12px;
        color: var(--text-muted);
    }

    .surface {
        border-radius: var(--radius-lg);
        background: var(--bg-elevated);
        box-shadow: inset 0 0 0 1px var(--border-subtle);
        min-width: 0;
    }

    .engine-list {
        display: flex;
        flex-direction: column;
        overflow: hidden;
    }

    .engine-option {
        display: grid;
        grid-template-columns: 18px minmax(0, 1fr) auto;
        align-items: center;
        gap: 12px;
        width: 100%;
        padding: 13px 16px;
        text-align: left;
        color: var(--text-primary);
        box-shadow: inset 0 -1px 0 var(--border-subtle);
        transition: background var(--dur-fast) var(--ease-out-quart);
    }

    .engine-option:last-child {
        box-shadow: none;
    }

    .engine-option:hover:not(:disabled) {
        background: var(--bg-hover);
    }

    .engine-option.active {
        background: color-mix(in srgb, var(--accent-color) 7%, transparent);
    }

    .engine-option.locked {
        opacity: 0.55;
    }

    .engine-option:disabled {
        cursor: default;
    }

    .radio {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 16px;
        height: 16px;
        border-radius: 50%;
        box-shadow: inset 0 0 0 1.5px var(--border-strong);
    }

    .radio.checked {
        box-shadow: inset 0 0 0 1.5px var(--accent-color);
    }

    .radio.checked::after {
        content: '';
        width: 8px;
        height: 8px;
        border-radius: 50%;
        background: var(--accent-color);
    }

    .engine-main {
        display: flex;
        flex-direction: column;
        gap: 2px;
        min-width: 0;
    }

    .engine-title {
        display: flex;
        align-items: center;
        gap: 8px;
        font-size: 13.5px;
        font-weight: 600;
    }

    .engine-profile {
        padding: 1px 7px;
        border-radius: 999px;
        background: color-mix(in srgb, var(--accent-color) 9%, transparent);
        box-shadow: inset 0 0 0 1px var(--border-subtle);
        color: var(--text-muted);
        font-size: 10px;
        font-weight: 600;
        letter-spacing: 0.03em;
        text-transform: uppercase;
    }

    .engine-purpose {
        font-size: 12.5px;
        color: var(--text-secondary);
    }

    .engine-specs {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .engine-state {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        flex: 0 0 auto;
        font-size: 11.5px;
        font-weight: 500;
        color: var(--text-muted);
    }

    .engine-option.active .engine-state {
        color: var(--accent-text);
    }

    .engine-note {
        padding: 0 3px;
        font-size: 12px;
        color: var(--text-muted);
    }

    .engine {
        padding: 14px 16px;
        display: flex;
        flex-direction: column;
        gap: 12px;
    }

    .engine-row {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: 16px;
    }

    .engine-copy {
        min-width: 0;
    }

    .state-line {
        display: flex;
        align-items: center;
        gap: 8px;
        font-size: 13px;
        font-weight: 500;
    }

    .state-dot {
        width: 7px;
        height: 7px;
        border-radius: 50%;
        background: var(--text-muted);
    }

    .state-dot.ok {
        background: #10b981;
    }

    .state-dot.busy {
        background: var(--accent-color);
        animation: pulse 1.2s ease-in-out infinite;
    }

    .state-dot.error {
        background: #ef4444;
    }

    .engine-hint {
        margin-top: 4px;
        max-width: 540px;
        font-size: 12.5px;
        line-height: 1.5;
        color: var(--text-secondary);
    }

    .gpu {
        display: flex;
        gap: 9px;
        padding-top: 10px;
        border-top: 1px solid var(--border-subtle);
        color: var(--text-muted);
    }

    .gpu > div {
        display: flex;
        flex-wrap: wrap;
        align-items: baseline;
        gap: 5px;
        min-width: 0;
    }

    .gpu strong {
        font-size: 12px;
        font-weight: 500;
        color: var(--text-primary);
    }

    .gpu-meta {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .gpu p {
        width: 100%;
        font-size: 11.5px;
        line-height: 1.4;
        color: var(--text-secondary);
    }

    .action {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 7px;
        flex: 0 0 auto;
        height: 32px;
        padding: 0 12px;
        border-radius: var(--radius-md);
        font-size: 12.5px;
        font-weight: 500;
        transition:
            background var(--dur-fast) var(--ease-out-quart),
            color var(--dur-fast) var(--ease-out-quart);
    }

    .action.primary {
        color: var(--color-on-accent);
        background: var(--accent-color);
    }

    .action.primary:hover:not(:disabled) {
        background: var(--accent-color-hover);
    }

    .action.secondary {
        color: var(--text-primary);
        background: var(--bg-hover);
    }

    .action.secondary:hover:not(:disabled) {
        background: var(--bg-active);
    }

    .action.secondary.danger {
        color: #ef4444;
        background: color-mix(in srgb, #ef4444 12%, transparent);
    }

    .action:disabled {
        opacity: 0.55;
        cursor: default;
    }

    .action.wide {
        width: 100%;
    }

    .action.armed {
        box-shadow: 0 0 0 2px var(--accent-ring);
    }

    .progress-wrap {
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .progress-track {
        height: 5px;
        border-radius: 999px;
        overflow: hidden;
        background: var(--bg-hover);
    }

    .progress-fill {
        height: 100%;
        width: 100%;
        transform-origin: left center;
        background: var(--accent-color);
        transition: transform 240ms var(--ease-out-quart);
    }

    .progress-fill.indeterminate {
        width: 36%;
        animation: slide 1.2s ease-in-out infinite;
    }

    .progress-meta {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .error-line {
        font-size: 12px;
        line-height: 1.5;
        color: #ef4444;
    }

    .engine-foot {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding-top: 9px;
        border-top: 1px solid var(--border-subtle);
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .two-col {
        display: grid;
        grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
        gap: 16px;
        align-items: start;
    }

    .behavior {
        display: flex;
        flex-direction: column;
    }

    .switch-row {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: 16px;
        width: 100%;
        padding: 13px 16px;
        text-align: left;
        color: var(--text-primary);
    }

    .switch-copy {
        display: flex;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
    }

    .switch-copy strong {
        font-size: 12.5px;
        font-weight: 500;
    }

    .switch-copy small {
        font-size: 11.5px;
        line-height: 1.45;
        color: var(--text-muted);
    }

    .switch {
        position: relative;
        flex: 0 0 auto;
        width: 34px;
        height: 20px;
        margin-top: 1px;
        border-radius: 999px;
        background: var(--bg-active);
        transition: background var(--dur-fast) var(--ease-out-quart);
    }

    .switch.on {
        background: var(--accent-color);
    }

    .knob {
        position: absolute;
        top: 3px;
        left: 3px;
        width: 14px;
        height: 14px;
        border-radius: 50%;
        background: var(--text-primary);
        transition: transform var(--dur-fast) var(--ease-spring);
    }

    .switch.on .knob {
        transform: translateX(14px);
        background: var(--color-on-accent);
    }

    .library {
        padding: 13px 16px;
        display: flex;
        flex-direction: column;
        gap: 9px;
    }

    .library-copy {
        font-size: 12.5px;
        line-height: 1.5;
        color: var(--text-secondary);
    }

    .library-note {
        font-size: 12px;
        line-height: 1.45;
        color: var(--text-muted);
    }

    .armed-note {
        color: var(--accent-text);
    }

    .library-head {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: 12px;
    }

    .library-count {
        font-size: 17px;
        font-weight: 600;
    }

    .library-current {
        margin-top: 2px;
        max-width: 260px;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .job-stats {
        display: flex;
        flex-wrap: wrap;
        gap: 10px;
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .job-stats .bad {
        color: #ef4444;
    }

    .facts {
        display: grid;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        gap: 1px;
        overflow: hidden;
        background: var(--border-subtle);
    }

    .fact {
        display: grid;
        grid-template-columns: 15px 74px minmax(0, 1fr);
        align-items: baseline;
        gap: 8px;
        padding: 11px 14px;
        background: var(--bg-elevated);
        color: var(--text-muted);
    }

    .fact-label {
        font-size: 11.5px;
        font-weight: 500;
        color: var(--text-primary);
    }

    .fact-value {
        font-size: 12px;
        line-height: 1.4;
    }

    .tabular-num {
        font-variant-numeric: tabular-nums;
    }

    @keyframes pulse {
        0%,
        100% {
            opacity: 0.45;
        }
        50% {
            opacity: 1;
        }
    }

    @keyframes slide {
        0% {
            transform: translateX(-110%);
        }
        100% {
            transform: translateX(320%);
        }
    }

    @media (max-width: 900px) {
        .two-col,
        .facts {
            grid-template-columns: minmax(0, 1fr);
        }

        .sync-head {
            flex-direction: column;
            gap: 10px;
        }
    }

    @media (max-width: 640px) {
        .sync-view {
            padding: 18px 16px 40px;
        }

        .engine-row,
        .library-head {
            flex-direction: column;
        }

        .engine-row .action,
        .library-head .action {
            width: 100%;
        }

        .engine-option {
            grid-template-columns: 18px minmax(0, 1fr);
        }

        .engine-state {
            grid-column: 2;
        }

        .engine-foot {
            flex-direction: column;
            align-items: flex-start;
        }

        .fact {
            grid-template-columns: 15px 64px minmax(0, 1fr);
        }
    }
</style>
