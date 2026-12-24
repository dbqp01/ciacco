package io.ciacco.app.core

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.Log
import io.ciacco.app.ffi.AndroidAudioContext
import io.ciacco.app.ffi.AndroidEventSink
import io.ciacco.app.ffi.CoreHandle
import io.ciacco.app.sync.SyncScheduler
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.Locale
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.max
import kotlin.math.roundToInt

sealed interface BootState {
    data object Loading : BootState
    data object Ready : BootState
    data class Failed(val message: String) : BootState
}

sealed interface SyncState {
    data object Idle : SyncState
    data class Running(val stage: String, val current: Long, val total: Long) : SyncState
    data class Done(val result: SyncResultOut) : SyncState
    data class Failed(val message: String) : SyncState
}

sealed interface DelegateState {
    data object Idle : DelegateState
    data class Running(val kind: String, val trackTitle: String) : DelegateState
    data class Done(val kind: String, val jobId: String) : DelegateState
    data class Failed(val kind: String, val message: String) : DelegateState
}

/**
 * Single owner of the native core and of every value the Compose tree reads.
 * All FFI calls run on [Dispatchers.IO]; events from `AndroidEventSink` may
 * arrive on any Rust thread and only touch thread-safe flows.
 */
class CoreRepository(context: Context) : AndroidEventSink {
    private val appContext = context.applicationContext
    val prefs = DevicePrefs(appContext)

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val ytmSidecar = YtmSidecarManager(appContext)
    private val ytmPrefs = appContext.getSharedPreferences("ciacco_local_ytm", Context.MODE_PRIVATE)
    private val ytmOperation = Mutex()
    private val ytmIntentLock = Any()
    private val ytmGeneration = AtomicLong(0)
    @Volatile private var ytmShuttingDown = false
    private var ytmMonitorJob: Job? = null
    val bundledYtmAvailable: Boolean = ytmSidecar.available
    private val _bundledYtmEnabled = MutableStateFlow(ytmPrefs.getBoolean(YTM_INTENT, false))
    val bundledYtmEnabled: StateFlow<Boolean> = _bundledYtmEnabled.asStateFlow()
    private val _ytmSidecarStatus = MutableStateFlow(YtmSidecarStatus.Idle)
    val ytmSidecarStatus: StateFlow<YtmSidecarStatus> = _ytmSidecarStatus.asStateFlow()
    private val ready = CompletableDeferred<CoreHandle>()

    private val _boot = MutableStateFlow<BootState>(BootState.Loading)
    val boot: StateFlow<BootState> = _boot.asStateFlow()

    private val _player = MutableStateFlow(PlayerSnapshot.IDLE)
    val player: StateFlow<PlayerSnapshot> = _player.asStateFlow()

    private val _library = MutableStateFlow(LibrarySnapshot.EMPTY)
    val library: StateFlow<LibrarySnapshot> = _library.asStateFlow()

    private val _settings = MutableStateFlow(AppUiSettings.DEFAULT)
    val settings: StateFlow<AppUiSettings> = _settings.asStateFlow()

    private val _queue = MutableStateFlow<List<QueueItem>>(emptyList())
    val queue: StateFlow<List<QueueItem>> = _queue.asStateFlow()

    private val _jobs = MutableStateFlow<List<JobInfo>>(emptyList())
    val jobs: StateFlow<List<JobInfo>> = _jobs.asStateFlow()

    private val _pairing = MutableStateFlow<SyncPairing?>(null)
    val pairing: StateFlow<SyncPairing?> = _pairing.asStateFlow()

    private val _coverAccent = MutableStateFlow<String?>(null)
    val coverAccent: StateFlow<String?> = _coverAccent.asStateFlow()

    private val _coverPalette = MutableStateFlow<CoverPalette?>(null)
    val coverPalette: StateFlow<CoverPalette?> = _coverPalette.asStateFlow()

    private val _exclusions = MutableStateFlow(RecommendationExclusions.EMPTY)
    val exclusions: StateFlow<RecommendationExclusions> = _exclusions.asStateFlow()

    private val _artistPhotos = MutableStateFlow<Map<String, String>>(emptyMap())
    val artistPhotos: StateFlow<Map<String, String>> = _artistPhotos.asStateFlow()

    private val _remoteLibraryTracks = MutableStateFlow<List<RemoteLibraryTrackUi>>(emptyList())
    val remoteLibraryTracks: StateFlow<List<RemoteLibraryTrackUi>> = _remoteLibraryTracks.asStateFlow()

    private val _progress = MutableStateFlow(ProgressSnapshot.IDLE)
    val progress: StateFlow<ProgressSnapshot> = _progress.asStateFlow()

    private val _syncState = MutableStateFlow<SyncState>(SyncState.Idle)
    val syncState: StateFlow<SyncState> = _syncState.asStateFlow()

    private val _delegateState = MutableStateFlow<DelegateState>(DelegateState.Idle)
    val delegateState: StateFlow<DelegateState> = _delegateState.asStateFlow()

    private val _remote = MutableStateFlow<RemoteNowPlaying?>(null)
    val remote: StateFlow<RemoteNowPlaying?> = _remote.asStateFlow()

    private val _plugins = MutableStateFlow<List<PluginInfoUi>>(emptyList())
    val plugins: StateFlow<List<PluginInfoUi>> = _plugins.asStateFlow()

    private val _marketplace = MutableStateFlow<List<RegistryEntryUi>>(emptyList())
    val marketplace: StateFlow<List<RegistryEntryUi>> = _marketplace.asStateFlow()

    private val _marketplaceLoading = MutableStateFlow(false)
    val marketplaceLoading: StateFlow<Boolean> = _marketplaceLoading.asStateFlow()

    private val _marketplaceError = MutableStateFlow<String?>(null)
    val marketplaceError: StateFlow<String?> = _marketplaceError.asStateFlow()

    private val _messages = MutableSharedFlow<String>(extraBufferCapacity = 8)
    val messages: SharedFlow<String> = _messages.asSharedFlow()

    @Volatile private var core: CoreHandle? = null
    @Volatile private var accentPath: String? = null
    @Volatile private var lastArtworkId: String? = null
    @Volatile private var lastArtworkDark: Boolean? = null
    @Volatile private var nowPlayingVisible = false
    @Volatile private var visualizerActive = false

    private var accentJob: Job? = null
    private var progressJob: Job? = null
    private var reloadJob: Job? = null
    private var artistWarmJob: Job? = null
    private val attemptedArtistKeys = mutableSetOf<String>()
    @Volatile private var metersEnabled = false

    init {
        scope.launch { bootCore() }
    }

    private suspend fun bootCore() {
        try {
            val dir = File(appContext.filesDir, "core")
            if (ownsBundledYtm()) runCatching { ytmSidecar.clearCoreCredential() }
            AndroidAudioContext.prepare(appContext)
            val handle = CoreHandle.boot(
                appData = dir.absolutePath,
                cache = File(appContext.cacheDir, "core").absolutePath,
                playlists = File(dir, "Playlists").absolutePath,
                logs = File(dir, "logs").absolutePath,
                enableAudio = true,
                sink = this,
            )
            core = handle
            refreshSettingsNow(handle)
            // A persisted descriptor has the previous process's port. Disable
            // it and discard only our ephemeral credential before any view can
            // query a stale origin. The user's intent is kept separately.
            if (ownsBundledYtm()) {
                runCatching { disableBundledYtmCore(handle) }
                    .onFailure { _ytmSidecarStatus.value = YtmSidecarStatus.Unavailable }
                runCatching { ytmSidecar.clearCoreCredential() }
            } else if (bundledYtmAvailable) {
                // An older PC-configured source must not silently become the
                // packaged mobile source. Leave its config intact until the
                // user explicitly activates the local connector.
                runCatching { disableBundledYtmCore(handle, clearConnectorConfig = false) }
                    .onFailure { _ytmSidecarStatus.value = YtmSidecarStatus.Unavailable }
            }
            refreshLibraryNow(handle)
            refreshPlayerNow(handle)
            refreshQueueNow(handle)
            refreshPairingNow(handle)
            refreshJobsNow(handle)
            runCatching { refreshPluginsNow(handle) }
            runCatching { refreshExclusionsNow(handle) }
            runCatching { refreshArtistPhotosNow(handle) }
            runCatching { refreshRemoteLibraryTracksNow(handle) }
            _boot.value = BootState.Ready
            ready.complete(handle)
            if (ownsBundledYtm()) scheduleYtmReconcile()
            scheduleWarmArtistPhotos()
        } catch (c: CancellationException) {
            throw c
        } catch (t: Throwable) {
            _boot.value = BootState.Failed(t.message ?: t.javaClass.simpleName)
            ready.completeExceptionally(t)
        }
    }

    override fun onEvent(eventJson: String) {
        when (val event = parseCoreEvent(eventJson)) {
            is CoreEvent.Playback -> {
                _player.value = event.snapshot
                refreshAccent()
            }
            CoreEvent.SettingsChanged -> reloadSettings()
            CoreEvent.LibraryUpdated -> reloadLibrary()
            is CoreEvent.SyncProgress -> {
                _syncState.value = SyncState.Running(event.stage, event.current, event.total)
            }
            is CoreEvent.JobProgress -> reloadJobs()
            is CoreEvent.MediaControlAction -> Unit
            null -> Unit
        }
    }

    private suspend fun handle(): CoreHandle = core ?: ready.await()

    suspend fun <T> runCore(block: (CoreHandle) -> T): Result<T> = withContext(Dispatchers.IO) {
        try {
            Result.success(block(handle()))
        } catch (c: CancellationException) {
            throw c
        } catch (t: Throwable) {
            Result.failure(t)
        }
    }

    suspend fun errorMessage(block: suspend () -> Unit): String? = try {
        block()
        null
    } catch (c: CancellationException) {
        throw c
    } catch (t: Throwable) {
        t.message ?: t.javaClass.simpleName
    }

    fun notify(message: String) {
        _messages.tryEmit(message)
    }

    // --- Refresh -----------------------------------------------------------

    private fun reloadSettings() {
        scope.launch { runCore { refreshSettingsNow(it) }.onSuccess { refreshProgressLoop() } }
    }

    private fun reloadLibrary() {
        if (reloadJob?.isActive == true) return
        reloadJob = scope.launch {
            delay(150)
            runCore { refreshLibraryNow(it) }
        }
    }

    private fun reloadJobs() {
        scope.launch {
            delay(250)
            runCore { refreshJobsNow(it) }
        }
    }

    fun refreshLibrary() {
        scope.launch { runCore { refreshLibraryNow(it) } }
    }

    fun refreshJobs() {
        scope.launch { runCore { refreshJobsNow(it) } }
    }

    fun refreshQueue() {
        scope.launch { runCore { refreshQueueNow(it) } }
    }

    fun refreshPairing() {
        scope.launch { runCore { refreshPairingNow(it) } }
    }

    private fun refreshSettingsNow(h: CoreHandle) {
        publishSettings(parseAppSettings(h.settingsJson()))
        refreshAccent()
    }

    private fun publishSettings(updated: AppUiSettings) {
        val internetChanged = _settings.value.internetEnabled != updated.internetEnabled
        _settings.value = updated
        if (internetChanged && _boot.value == BootState.Ready && ownsBundledYtm()) {
            scheduleYtmReconcile()
        }
    }

    private fun refreshLibraryNow(h: CoreHandle) {
        _library.value = parseLibrarySnapshot(h.librarySnapshotJson())
        runCatching { refreshRemoteLibraryTracksNow(h) }
        if (_boot.value == BootState.Ready) {
            scheduleWarmArtistPhotos()
        }
    }

    private fun scheduleWarmArtistPhotos(force: Boolean = false) {
        if (!_settings.value.internetEnabled) return
        val artists = _library.value.artists
        if (artists.isEmpty()) return
        if (force) {
            synchronized(attemptedArtistKeys) { attemptedArtistKeys.clear() }
        }
        val cachedKeys = _artistPhotos.value.keys.map { it.trim().lowercase(Locale.ROOT) }.toSet()
        val missing = artists
            .sortedByDescending { it.trackCount }
            .map { it.name.trim() }
            .filter { name ->
                val key = name.lowercase(Locale.ROOT)
                key.isNotEmpty() &&
                    key !in cachedKeys &&
                    synchronized(attemptedArtistKeys) { key !in attemptedArtistKeys }
            }
            .distinct()
            .take(ARTIST_WARM_BATCH_LIMIT)
        if (missing.isEmpty() || artistWarmJob?.isActive == true) return
        synchronized(attemptedArtistKeys) {
            missing.forEach { attemptedArtistKeys.add(it.lowercase(Locale.ROOT)) }
        }
        artistWarmJob = scope.launch {
            warmArtistPhotos(missing, limit = ARTIST_WARM_BATCH_LIMIT)
                .onSuccess { warmed ->
                    if (warmed > 0) {
                        Log.i(TAG, "warmArtistPhotos warmed $warmed/${missing.size} artists")
                    } else {
                        Log.d(TAG, "warmArtistPhotos warmed 0/${missing.size} artists")
                    }
                }
                .onFailure { err ->
                    Log.w(TAG, "warmArtistPhotos failed for ${missing.size} artists", err)
                }
        }
    }

    private fun refreshExclusionsNow(h: CoreHandle) {
        _exclusions.value = parseRecommendationExclusions(h.localRecommendationExclusionsJson())
    }

    private fun refreshArtistPhotosNow(h: CoreHandle) {
        _artistPhotos.value = parseArtistPhotosMap(h.cachedArtistPhotosJson())
    }

    private fun refreshRemoteLibraryTracksNow(h: CoreHandle) {
        _remoteLibraryTracks.value = parseRemoteLibraryTracks(h.libraryRemoteTracksJson())
    }

    private fun refreshPlayerNow(h: CoreHandle) {
        _player.value = parsePlayerSnapshot(h.playerSnapshotJson())
        refreshAccent()
    }

    private fun refreshQueueNow(h: CoreHandle) {
        _queue.value = parseQueue(h.queueJson())
    }

    private fun refreshPairingNow(h: CoreHandle) {
        _pairing.value = parsePairing(h.syncPairingJson())
    }

    private fun refreshJobsNow(h: CoreHandle) {
        _jobs.value = parseJobs(h.jobsJson())
    }

    private fun refreshPluginsNow(h: CoreHandle) {
        _plugins.value = parsePluginList(h.listPluginsJson())
    }

    private fun refreshAccent() {
        val artworkId = _player.value.artworkId
        val follow = _settings.value.followAlbumCoverColor
        val dark = _settings.value.theme != "light"
        if (!follow || artworkId == null) {
            lastArtworkId = null
            lastArtworkDark = null
            accentPath = null
            _coverAccent.value = null
            _coverPalette.value = null
            return
        }
        // Avoid redundant FFI `artworkPath` calls on play/pause/seek/volume events.
        if (artworkId == lastArtworkId && dark == lastArtworkDark && accentPath != null) return
        val resolved = runCatching { core?.artworkPath(artworkId) }.getOrNull() ?: return
        val cacheKey = "$resolved|$dark"
        lastArtworkId = artworkId
        lastArtworkDark = dark
        if (cacheKey == accentPath) return
        accentPath = cacheKey
        accentJob?.cancel()
        accentJob = scope.launch {
            runCore { it.coverThemeJson(resolved, dark) }.onSuccess { raw ->
                val palette = parseCoverPalette(raw)
                _coverPalette.value = palette
                _coverAccent.value = palette?.accent
            }
        }
    }

    // --- Playback ----------------------------------------------------------

    private fun dispatch(json: JSONObject, refreshRows: Boolean = false) {
        scope.launch {
            runCore { parsePlayerSnapshot(it.dispatchCommandJson(json.toString())) }
                .onSuccess { _player.value = it }
                .onFailure { notify(it.message ?: "No se pudo reproducir") }
            if (refreshRows) refreshQueue()
        }
    }

    fun playQueueIndex(index: Int, entryId: String?) {
        val command = queueSelectionCommand(queue.value, index, entryId)
        if (command == null) {
            refreshQueue()
            notify("La cola cambió. Vuelve a elegir la pista.")
            return
        }
        dispatch(command, refreshRows = true)
    }

    fun toggle() = dispatch(JSONObject().put("kind", "toggle"))
    fun pause() = dispatch(JSONObject().put("kind", "pause"))
    fun resume() = dispatch(JSONObject().put("kind", "resume"))
    fun next() = dispatch(JSONObject().put("kind", "next"))
    fun previous() = dispatch(JSONObject().put("kind", "previous"))
    fun stop() = dispatch(JSONObject().put("kind", "stop"))
    fun seek(positionMs: Long) = dispatch(JSONObject().put("kind", "seek").put("position_ms", positionMs))
    fun setVolume(volume: Float) =
        dispatch(JSONObject().put("kind", "set_volume").put("volume", volume.coerceIn(0f, 1f)))
    fun setShuffle(enabled: Boolean) =
        dispatch(JSONObject().put("kind", "set_shuffle").put("enabled", enabled), refreshRows = true)
    fun setLoop(mode: LoopMode) =
        dispatch(JSONObject().put("kind", "set_loop").put("mode", mode.wire))
    fun setSleepTimer(timer: SleepTimer) {
        val mode = when (timer) {
            SleepTimer.Off -> JSONObject().put("kind", "off")
            SleepTimer.EndOfTrack -> JSONObject().put("kind", "end_of_track")
            is SleepTimer.Minutes -> JSONObject().put("kind", "minutes").put("minutes", timer.minutes)
        }
        dispatch(JSONObject().put("kind", "set_sleep_timer").put("mode", mode))
    }

    fun playTracks(trackIds: List<Long>, startIndex: Int = 0) {
        scope.launch {
            runCore { parsePlayerSnapshot(it.playTracks(trackIds, startIndex.coerceAtLeast(0).toUInt())) }
                .onSuccess { _player.value = it; refreshQueue() }
                .onFailure { notify(it.message ?: "No se pudo reproducir") }
        }
    }

    fun playPlaylist(path: String) {
        scope.launch {
            runCore { parsePlayerSnapshot(it.playPlaylist(path)) }
                .onSuccess { _player.value = it; refreshQueue() }
                .onFailure { notify(it.message ?: "La lista no tiene canciones disponibles") }
        }
    }

    fun enqueue(trackIds: List<Long>) {
        scope.launch {
            runCore { parsePlayerSnapshot(it.enqueueTracks(trackIds)) }
                .onSuccess {
                    _player.value = it
                    refreshQueue()
                }
                .onFailure { notify(it.message ?: "No se pudo añadir a la cola") }
        }
    }

    fun moveInQueue(from: Int, to: Int) {
        scope.launch {
            runCore { parsePlayerSnapshot(it.moveInQueue(from.toUInt(), to.toUInt())) }
                .onSuccess { _player.value = it; refreshQueue() }
        }
    }

    fun removeFromQueue(index: Int) {
        scope.launch {
            runCore { parsePlayerSnapshot(it.removeFromQueue(index.toUInt())) }
                .onSuccess { _player.value = it; refreshQueue() }
        }
    }

    fun clearQueue() {
        scope.launch {
            runCore { parsePlayerSnapshot(it.clearQueue()) }
                .onSuccess { _player.value = it; refreshQueue() }
        }
    }

    fun clearQueueExceptCurrent() {
        scope.launch {
            runCore { parsePlayerSnapshot(it.clearQueueExceptCurrent()) }
                .onSuccess { _player.value = it; refreshQueue() }
                .onFailure { notify(it.message ?: "No se pudo limpiar la cola") }
        }
    }

    fun playLocalStation(trackId: Long, candidateIds: List<Long> = emptyList()) {
        scope.launch {
            runCore { parsePlayerSnapshot(it.playLocalStation(trackId, candidateIds)) }
                .onSuccess { _player.value = it; refreshQueue() }
                .onFailure { notify(it.message ?: "No se pudo reproducir") }
        }
    }

    fun playLocalContext(
        trackIds: List<Long>,
        startIndex: Int = 0,
        candidateIds: List<Long> = emptyList(),
    ) {
        scope.launch {
            runCore {
                parsePlayerSnapshot(
                    it.playLocalContext(trackIds, startIndex.coerceAtLeast(0).toUInt(), candidateIds),
                )
            }
                .onSuccess { _player.value = it; refreshQueue() }
                .onFailure { notify(it.message ?: "No se pudo reproducir") }
        }
    }

    suspend fun saveQueuePlaylist(name: String): Result<CustomPlaylist> =
        runCore { JSONObject(it.saveQueuePlaylistJson(name)).toCustomPlaylist() }
            .onSuccess { refreshLibrary() }

    suspend fun playPluginQueue(
        pluginId: String,
        items: List<PluginSearchItemUi>,
        startIndex: Int = 0,
        preserveQueue: Boolean = false,
    ): Result<PlayerSnapshot> = runCore { h ->
        val rows = JSONArray(items.map { it.toPluginTrackJsonObject() })
        val snap = parsePlayerSnapshot(
            h.playPluginQueue(pluginId, rows.toString(), startIndex.coerceAtLeast(0).toUInt(), preserveQueue),
        )
        _player.value = snap
        refreshQueueNow(h)
        snap
    }

    suspend fun unifiedPlayQueue(
        rows: List<UnifiedQueueRowInput>,
        startIndex: Int = 0,
    ): Result<PlayerSnapshot> = runCore { h ->
        val array = JSONArray(rows.map { it.toJsonObject() })
        val snap = parsePlayerSnapshot(
            h.unifiedPlayQueue(array.toString(), startIndex.coerceAtLeast(0).toUInt()),
        )
        _player.value = snap
        refreshQueueNow(h)
        snap
    }

    suspend fun unifiedEnqueue(rows: List<UnifiedQueueRowInput>): Result<PlayerSnapshot> =
        runCore { h ->
            val array = JSONArray(rows.map { it.toJsonObject() })
            val snap = parsePlayerSnapshot(h.unifiedEnqueue(array.toString()))
            _player.value = snap
            refreshQueueNow(h)
            snap
        }

    suspend fun similarTracks(trackId: Long, limit: Int = 20): Result<List<SimilarTrackUi>> =
        runCore { parseSimilarTracks(it.similarTracksJson(trackId, limit.coerceIn(1, 50).toUInt())) }

    // --- Smart Dislike & Reactions -----------------------------------------

    suspend fun refreshExclusions(): Result<RecommendationExclusions> =
        runCore { h ->
            val parsed = parseRecommendationExclusions(h.localRecommendationExclusionsJson())
            _exclusions.value = parsed
            parsed
        }

    suspend fun recommendationExcluded(
        kind: String,
        provider: String,
        target: String,
    ): Result<Boolean> = runCore { it.recommendationExcluded(kind, provider, target) }

    suspend fun setRecommendationExclusion(
        kind: String,
        provider: String,
        target: String,
        credit: String = "",
        excluded: Boolean,
    ): Result<Unit> = runCore { h ->
        h.setRecommendationExclusion(kind, provider, target, credit, excluded)
        refreshExclusionsNow(h)
        refreshPlayerNow(h)
        refreshQueueNow(h)
    }

    suspend fun dislikeLocalTrack(track: Track): Result<Unit> =
        setRecommendationExclusion(
            kind = "track",
            provider = "",
            target = track.path,
            credit = track.artistLine,
            excluded = true,
        )

    suspend fun undoDislikeLocalTrack(track: Track): Result<Unit> =
        setRecommendationExclusion(
            kind = "track",
            provider = "",
            target = track.path,
            credit = track.artistLine,
            excluded = false,
        )

    suspend fun pluginTrackReaction(pluginId: String, remoteId: String): Result<String> =
        runCore { it.pluginTrackReaction(pluginId, remoteId) }

    suspend fun pluginTrackReactions(
        pluginId: String,
        remoteIds: List<String>,
    ): Result<Map<String, String>> = runCore {
        parseReactionsMap(it.pluginTrackReactionsJson(pluginId, remoteIds))
    }

    suspend fun setPluginTrackReaction(
        pluginId: String,
        remoteId: String,
        reaction: String,
        hint: VoteHintPayload? = null,
    ): Result<Unit> = runCore { h ->
        h.setPluginTrackReaction(pluginId, remoteId, reaction, hint?.toJson().orEmpty())
        refreshPlayerNow(h)
        refreshQueueNow(h)
    }

    suspend fun dislikePluginTrack(pluginId: String, item: PluginSearchItemUi): Result<Unit> =
        setPluginTrackReaction(
            pluginId = pluginId,
            remoteId = item.remoteId,
            reaction = "dislike",
            hint = VoteHintPayload(item.title, item.artists, item.album, item.durationMs),
        )

    suspend fun toggleSavedArtist(
        name: String,
        providerId: String = "",
        remoteId: String = "",
    ): Result<AppUiSettings> = runCore { h ->
        val updated = parseAppSettings(h.toggleSavedArtistJson(name, providerId, remoteId))
        publishSettings(updated)
        updated
    }

    suspend fun coverTheme(
        artworkPath: String,
        dark: Boolean = _settings.value.theme != "light",
    ): Result<CoverPalette?> = runCore { parseCoverPalette(it.coverThemeJson(artworkPath, dark)) }

    suspend fun themeRamp(
        accentHex: String,
        dark: Boolean = _settings.value.theme != "light",
    ): Result<ThemeRamp?> = runCore { parseThemeRamp(it.themeRampJson(accentHex, dark)) }

    suspend fun setInfiniteQueue(enabled: Boolean): Result<AppUiSettings> =
        patchSettings(JSONObject().put("infiniteQueue", enabled))

    suspend fun setInternetEnabled(enabled: Boolean): Result<AppUiSettings> =
        patchSettings(JSONObject().put("internetEnabled", enabled))

    suspend fun setControlsLayout(ids: List<String>): Result<AppUiSettings> =
        patchSettings(JSONObject().put("controlsLayout", JSONArray(ids)))

    // --- Settings ----------------------------------------------------------

    suspend fun patchSettings(patch: JSONObject): Result<AppUiSettings> =
        runCore { h ->
            val parsed = parseAppSettings(h.patchSettingsJson(patch.toString()))
            publishSettings(parsed)
            // Ambient mode swaps the active volume; refresh the player snapshot now.
            refreshPlayerNow(h)
            parsed
        }

    suspend fun updateSettings(block: (JSONObject) -> Unit): Result<AppUiSettings> =
        runCore { h ->
            val root = JSONObject(_settings.value.raw.toString())
            block(root)
            parseAppSettings(h.replaceSettingsJson(root.toString()))
        }.onSuccess { publishSettings(it); refreshAccent() }

    suspend fun setEqualizer(eq: EqState): Result<AppUiSettings> = runCore { h ->
        val root = JSONObject(_settings.value.raw.optJSONObject("equalizer")?.toString() ?: "{}")
        root.put("enabled", eq.enabled)
        root.put("preset", eq.preset)
        root.put("bands", JSONArray(eq.bands))
        root.put("bassGainDb", eq.bassGainDb.toDouble())
        root.put("bassFrequencyHz", eq.bassFrequencyHz.toDouble())
        root.put("balance", eq.balance.toDouble())
        root.put("loudness", eq.loudness)
        parseAppSettings(h.setEqualizerJson(root.toString()))
    }.onSuccess { publishSettings(it) }

    suspend fun lyrics(trackId: Long, force: Boolean = false): Result<LyricsResult> {
        val s = _settings.value
        return runCore {
            parseLyrics(it.lyricsJson(trackId, s.downloadLyricsOnline, s.saveLyricsToLrc, force))
        }
    }

    suspend fun saveLyrics(trackId: Long, lrc: String): Result<Unit> =
        runCore { it.saveLyricsLrc(trackId, lrc) }
            .onSuccess { refreshLibrary() }

    suspend fun artistInfo(name: String, refreshDays: Int? = null): Result<ArtistInfo> =
        runCore { parseArtistInfo(it.artistInfoJson(name, refreshDays?.toUInt())) }

    suspend fun resolveArtistCatalog(
        artistName: String,
        localAlbums: List<String> = emptyList(),
        forceRefresh: Boolean = false,
    ): Result<ResolvedArtistCatalogUi> = runCore {
        val raw = it.resolveArtistCatalogJson(
            artistName,
            JSONArray(localAlbums).toString(),
            forceRefresh,
        )
        parseResolvedArtistCatalog(raw)
    }

    suspend fun resolveArtistSource(artistName: String, providerId: String): Result<JSONObject> =
        runCore { JSONObject(it.resolveArtistSourceJson(artistName, providerId)) }

    suspend fun localArtistForSource(provider: String, remoteId: String): Result<String?> =
        runCore { it.localArtistForSource(provider, remoteId) }

    suspend fun cachedArtistPhotos(): Result<Map<String, String>> =
        runCore { h ->
            val map = parseArtistPhotosMap(h.cachedArtistPhotosJson())
            _artistPhotos.value = map
            map
        }

    suspend fun warmArtistPhotos(artistNames: List<String>, limit: Int = 24): Result<Int> =
        runCore { h ->
            val warmed = h.warmArtistPhotos(JSONArray(artistNames).toString(), limit.coerceAtLeast(1).toUInt()).toInt()
            refreshArtistPhotosNow(h)
            warmed
        }

    // --- Library -----------------------------------------------------------

    suspend fun addFolder(path: String): Result<Folder> =
        runCore { JSONObject(it.addFolder(path)).toFolder() }
            .onSuccess { refreshLibrary() }

    suspend fun addMusicFolder(): Result<Folder> {
        val music = android.os.Environment
            .getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_MUSIC)
        return addFolder(music.absolutePath)
    }

    suspend fun removeFolder(id: Long): Result<Unit> =
        runCore { it.removeFolder(id) }.onSuccess { refreshLibrary() }

    suspend fun scanLibrary(): Result<Int> =
        runCore { it.scanLibrary().toInt() }
            .onSuccess { refreshLibrary(); refreshJobs() }

    suspend fun analyzeLibrary(force: Boolean = false): Result<String> =
        runCore { it.analyzeLibrary(force) }
            .onSuccess { refreshJobs() }

    suspend fun trackAnalysis(trackId: Long): TrackAnalysis? =
        runCore { it.trackAnalysisJson(trackId)?.let(::parseTrackAnalysis) }.getOrNull()

    fun setLove(track: Track) {
        scope.launch {
            runCore { it.setTrackLove(track.id, if (track.love > 0) 0 else 1) }
                .onFailure { notify(it.message ?: "No se pudo guardar el favorito") }
        }
    }

    fun setRating(track: Track, rating: Int) {
        scope.launch {
            runCore { it.setTrackRating(track.id, rating.coerceIn(0, 10)) }
                .onFailure { notify(it.message ?: "No se pudo guardar la valoración") }
        }
    }

    suspend fun artworkFile(artworkId: String?): String? =
        if (artworkId == null) null
        else runCore { it.artworkPath(artworkId) }.getOrNull()

    /**
     * Decodes and compresses album artwork (local cached file or remote URL)
     * into a JPEG capped at [maxSizePx] for Media3 `MediaMetadata.artworkData`.
     */
    suspend fun artworkBytes(
        artworkId: String?,
        artworkUrl: String? = null,
        maxSizePx: Int = 512,
    ): ByteArray? = withContext(Dispatchers.IO) {
        val localPath = if (!artworkId.isNullOrBlank()) {
            runCore { it.artworkPath(artworkId) }.getOrNull()
        } else {
            null
        }
        val decoded = when {
            !localPath.isNullOrBlank() -> decodeScaledFile(localPath, maxSizePx)
            !artworkUrl.isNullOrBlank() &&
                (artworkUrl.startsWith("https://") || artworkUrl.startsWith("http://")) ->
                decodeScaledUrl(artworkUrl, maxSizePx)
            else -> null
        } ?: return@withContext null
        try {
            val scaled = scaleBitmapIfNeeded(decoded, maxSizePx)
            val result = compressJpegBounded(scaled, MEDIA_ARTWORK_MAX_BYTES)
            if (scaled !== decoded) scaled.recycle()
            decoded.recycle()
            result
        } catch (t: Throwable) {
            runCatching { decoded.recycle() }
            Log.w(TAG, "artworkBytes compression failed (id=$artworkId)", t)
            null
        }
    }

    private fun decodeScaledFile(path: String, maxSizePx: Int): Bitmap? = runCatching {
        val file = File(path)
        if (!file.isFile || file.length() <= 0L) return null
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        val opts = BitmapFactory.Options().apply {
            inSampleSize = computeInSampleSize(bounds.outWidth, bounds.outHeight, maxSizePx)
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        BitmapFactory.decodeFile(path, opts)
    }.onFailure { err ->
        Log.w(TAG, "decodeScaledFile failed for $path", err)
    }.getOrNull()

    private fun decodeScaledUrl(url: String, maxSizePx: Int): Bitmap? = runCatching {
        val conn = (URL(url).openConnection() as HttpURLConnection).apply {
            connectTimeout = 3_000
            readTimeout = 5_000
            instanceFollowRedirects = true
        }
        try {
            if (conn.responseCode !in 200..299) return null
            val raw = conn.inputStream.use { input ->
                val out = ByteArrayOutputStream()
                val buf = ByteArray(8 * 1024)
                var total = 0
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    total += read
                    if (total > REMOTE_ARTWORK_MAX_BYTES) return null
                    out.write(buf, 0, read)
                }
                out.toByteArray()
            }
            if (raw.isEmpty()) return null
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(raw, 0, raw.size, bounds)
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
            val opts = BitmapFactory.Options().apply {
                inSampleSize = computeInSampleSize(bounds.outWidth, bounds.outHeight, maxSizePx)
                inPreferredConfig = Bitmap.Config.ARGB_8888
            }
            BitmapFactory.decodeByteArray(raw, 0, raw.size, opts)
        } finally {
            conn.disconnect()
        }
    }.onFailure { err ->
        Log.w(TAG, "decodeScaledUrl failed for $url", err)
    }.getOrNull()

    private fun computeInSampleSize(width: Int, height: Int, maxSizePx: Int): Int {
        var sample = 1
        val largest = max(width, height)
        while (largest / sample > maxSizePx * 2) {
            sample *= 2
        }
        return sample
    }

    private fun scaleBitmapIfNeeded(bitmap: Bitmap, maxSizePx: Int): Bitmap {
        val w = bitmap.width
        val h = bitmap.height
        val largest = max(w, h)
        if (largest <= maxSizePx || w <= 0 || h <= 0) return bitmap
        val ratio = maxSizePx.toFloat() / largest.toFloat()
        val dstW = (w * ratio).roundToInt().coerceAtLeast(1)
        val dstH = (h * ratio).roundToInt().coerceAtLeast(1)
        return Bitmap.createScaledBitmap(bitmap, dstW, dstH, true)
    }

    private fun compressJpegBounded(bitmap: Bitmap, maxBytes: Int): ByteArray? {
        val out = ByteArrayOutputStream()
        if (!bitmap.compress(Bitmap.CompressFormat.JPEG, 82, out)) return null
        if (out.size() <= maxBytes) return out.toByteArray()
        out.reset()
        if (!bitmap.compress(Bitmap.CompressFormat.JPEG, 65, out)) return null
        return out.toByteArray().takeIf { it.isNotEmpty() && it.size <= maxBytes }
    }

    suspend fun searchTracks(query: String, limit: Int = 100, offset: Int = 0): Result<SearchPage> =
        runCore { parseSearchPage(it.searchTracksJson(query, limit.toUInt(), offset.toUInt())) }

    // --- Playlists ---------------------------------------------------------

    suspend fun playlistEntries(path: String): Result<List<String>> =
        runCore { h ->
            val array = JSONArray(h.playlistEntriesJson(path))
            (0 until array.length()).mapNotNull { array.optString(it).takeIf(String::isNotBlank) }
        }

    suspend fun createPlaylist(name: String, trackPaths: List<String>): Result<CustomPlaylist> =
        runCore { JSONObject(it.createPlaylistJson(name, trackPaths)).toCustomPlaylist() }
            .onSuccess { refreshLibrary() }

    suspend fun renamePlaylist(path: String, name: String): Result<CustomPlaylist> =
        runCore { JSONObject(it.renamePlaylistJson(path, name)).toCustomPlaylist() }
            .onSuccess { refreshLibrary() }

    suspend fun deletePlaylist(path: String): Result<Unit> =
        runCore { it.deletePlaylist(path) }.onSuccess { refreshLibrary() }

    suspend fun addToPlaylist(playlist: CustomPlaylist, trackPath: String): Result<Unit> {
        if (trackPath in playlist.trackPaths) return Result.success(Unit)
        return runCore { it.setPlaylistTracks(playlist.id, playlist.trackPaths + trackPath) }
            .onSuccess { refreshLibrary() }
    }

    suspend fun removeFromPlaylist(playlist: CustomPlaylist, trackPath: String): Result<Unit> =
        runCore {
            it.setPlaylistTracks(playlist.id, playlist.trackPaths.filterNot { p -> p == trackPath })
        }.onSuccess { refreshLibrary() }

    suspend fun setPlaylistTracks(playlist: CustomPlaylist, trackPaths: List<String>): Result<Unit> =
        runCore { it.setPlaylistTracks(playlist.id, trackPaths) }
            .onSuccess { refreshLibrary() }

    // --- Jobs --------------------------------------------------------------

    fun cancelJob(jobId: String) {
        scope.launch { runCore { it.cancelJob(jobId) }.onSuccess { refreshJobs() } }
    }

    // --- LAN sync ----------------------------------------------------------

    suspend fun discover(timeoutMs: Int = 2500): Result<List<DiscoveredServer>> {
        // mDNS replies are filtered out on many devices unless a multicast
        // lock is held while browsing.
        val wifi = appContext.getSystemService(Context.WIFI_SERVICE) as? android.net.wifi.WifiManager
        val lock = wifi?.createMulticastLock("ciacco-mdns")?.apply {
            setReferenceCounted(false)
            acquire()
        }
        try {
            return runCore { parseDiscoveredServers(it.syncDiscoverJson(timeoutMs.toUInt())) }
        } finally {
            lock?.let { if (it.isHeld) it.release() }
        }
    }

    suspend fun pair(pairingUrl: String, token: String? = null): Result<SyncPairing> =
        runCore {
            parsePairing(it.syncPairJson(pairingUrl, token?.takeIf(String::isNotBlank)))
                ?: error("El servidor no devolvió un emparejamiento válido")
        }.onSuccess { _pairing.value = it }

    suspend fun forgetPairing(): Result<Unit> =
        runCore { it.syncForget() }
            .onSuccess {
                _pairing.value = null
                SyncScheduler(appContext).cancel()
            }

    suspend fun syncMirrorRoot(): Result<String> = runCore { it.syncMirrorRoot() }

    suspend fun hasPairing(): Boolean {
        if (_pairing.value != null) return true
        runCore { refreshPairingNow(it) }
        return _pairing.value != null
    }

    suspend fun syncNow(): Result<SyncResultOut> {
        val current = _pairing.value ?: runCore { refreshPairingNow(it) }.let { _pairing.value }
        if (current == null) {
            _syncState.value = SyncState.Failed("Empareja primero con un PC")
            return Result.failure(IllegalStateException("Sin emparejamiento"))
        }
        _syncState.value = SyncState.Running("connecting", 0, 0)
        return runCore { parseSyncResult(it.syncLibraryJson(current.url, current.token)) }
            .onSuccess {
                _syncState.value = SyncState.Done(it)
                prefs.lastSyncAt = System.currentTimeMillis()
                prefs.lastSyncError = null
                refreshLibrary()
                refreshJobs()
                refreshPairing()
            }
            .onFailure {
                _syncState.value = SyncState.Failed(it.message ?: "Falló la sincronización")
                prefs.lastSyncError = it.message
            }
    }

    fun cancelSync() {
        scope.launch { runCore { it.syncCancel() } }
    }

    fun cancelDelegate() {
        scope.launch { runCore { it.delegateCancel() } }
    }

    suspend fun delegateTrack(kind: String, trackId: Long, trackTitle: String): Result<String> {
        _delegateState.value = DelegateState.Running(kind, trackTitle)
        return runCore { it.delegateTrackJob(kind, trackId) }
            .onSuccess {
                _delegateState.value = DelegateState.Done(kind, it)
                refreshLibrary()
                refreshJobs()
            }
            .onFailure {
                _delegateState.value = DelegateState.Failed(kind, it.message ?: "Falló la delegación")
            }
    }

    suspend fun remoteNowPlaying(): RemoteNowPlaying? =
        runCore { parseRemoteNowPlaying(it.remoteNowPlayingJson()) }.getOrNull()
            .also { _remote.value = it }

    fun remoteControl(action: String, positionMs: Long? = null, volume: Float? = null) {
        scope.launch {
            runCore {
                it.remoteControl(
                    action,
                    positionMs?.toULong(),
                    volume?.coerceIn(0f, 1f),
                )
            }.onFailure { notify(it.message ?: "El PC no respondió") }
        }
    }

    fun remotePlay(path: String) {
        scope.launch {
            runCore { it.remotePlayTrack(path) }
                .onFailure { notify(it.message ?: "El PC no respondió") }
        }
    }

    // --- Plugins & Marketplace ---------------------------------------------

    suspend fun refreshPlugins(): Result<List<PluginInfoUi>> =
        runCore { h ->
            val items = parsePluginList(h.listPluginsJson())
            _plugins.value = items
            items
        }

    suspend fun fetchMarketplace(): Result<List<RegistryEntryUi>> {
        _marketplaceLoading.value = true
        _marketplaceError.value = null
        return try {
            runCore { h -> parseRegistryEntries(h.fetchMarketplaceJson()) }
                .onSuccess { _marketplace.value = it }
                .onFailure { _marketplaceError.value = it.message ?: "No se pudo cargar el catálogo" }
        } finally {
            _marketplaceLoading.value = false
        }
    }

    // --- Packaged Android YouTube Music (local process, not a PC service) ---

    private fun ownsBundledYtm(): Boolean = ytmPrefs.contains(YTM_INTENT)

    private fun ytmCurrent(epoch: Long): Boolean =
        !ytmShuttingDown && ytmGeneration.get() == epoch &&
            _bundledYtmEnabled.value && _settings.value.internetEnabled

    private fun scheduleYtmReconcile() {
        if (ytmShuttingDown) return
        val epoch = synchronized(ytmIntentLock) { ytmGeneration.incrementAndGet() }
        scope.launch { reconcileYtm(epoch) }
    }

    /** The user's intent survives temporary failures and process/app restarts.
     * The app owns startup independently of the lifetime of a Compose screen.
     */
    suspend fun setBundledYtmEnabled(enabled: Boolean): Result<Unit> = withContext(Dispatchers.IO) {
        if (enabled && !bundledYtmAvailable) {
            return@withContext Result.failure(IllegalStateException("YouTube Music local no está incluido en esta compilación."))
        }
        val epoch = synchronized(ytmIntentLock) {
            if (ytmShuttingDown || !ytmPrefs.edit().putBoolean(YTM_INTENT, enabled).commit()) null
            else {
                _bundledYtmEnabled.value = enabled
                ytmGeneration.incrementAndGet()
            }
        } ?: return@withContext Result.failure(IllegalStateException("No se pudo guardar el estado de YouTube Music."))
        scope.async { reconcileYtm(epoch) }.await()
    }

    private fun localYtmConfig(origin: String? = null): JSONObject = JSONObject()
        .put("baseUrl", origin ?: JSONObject.NULL)
        .put("token", JSONObject.NULL)
        .put("bearerToken", JSONObject.NULL)

    private fun disableBundledYtmCore(h: CoreHandle, clearConnectorConfig: Boolean = true) {
        val installed = JSONArray(h.listPluginsJson())
        if ((0 until installed.length()).any { index ->
                installed.optJSONObject(index)?.optJSONObject("manifest")?.optString("id") == YtmSidecarManager.PLUGIN_ID
            }) {
            // Explicit old PC credentials would otherwise outrank the local
            // sidecar file. Remove only these connector keys; keep library data.
            val config = if (clearConnectorConfig) localYtmConfig() else JSONObject()
            h.setPluginConfigJson(YtmSidecarManager.PLUGIN_ID, false, config.toString())
        }
    }

    private fun stopBundledYtm(h: CoreHandle) {
        ytmMonitorJob?.cancel()
        ytmMonitorJob = null
        try {
            disableBundledYtmCore(h)
        } finally {
            try {
                ytmSidecar.clearCoreCredential()
            } finally {
                ytmSidecar.stop()
            }
        }
    }

    private fun monitorBundledYtm(epoch: Long) {
        ytmMonitorJob?.cancel()
        ytmMonitorJob = scope.launch {
            while (ytmCurrent(epoch) && ytmSidecar.isAlive()) delay(600)
            if (!ytmCurrent(epoch)) return@launch
            ytmOperation.withLock {
                if (ytmCurrent(epoch) && !ytmSidecar.isAlive()) {
                    // No unbounded restart loop. The saved intent remains on;
                    // an explicit retry or the next app start can reconnect.
                    val h = handle()
                    runCatching { disableBundledYtmCore(h) }
                    runCatching { ytmSidecar.clearCoreCredential() }
                    runCatching { ytmSidecar.stop() }
                    runCatching { refreshPluginsNow(h) }
                    _ytmSidecarStatus.value = YtmSidecarStatus.Unavailable
                }
            }
        }
    }

    private suspend fun reconcileYtm(epoch: Long): Result<Unit> = ytmOperation.withLock {
        if (ytmShuttingDown || ytmGeneration.get() != epoch) return@withLock Result.success(Unit)
        val h = handle()
        try {
            if (!ytmCurrent(epoch) || !bundledYtmAvailable) {
                stopBundledYtm(h)
                refreshPluginsNow(h)
                if (ytmGeneration.get() == epoch) {
                    _ytmSidecarStatus.value = if (_bundledYtmEnabled.value && !bundledYtmAvailable) {
                        YtmSidecarStatus.Unavailable
                    } else YtmSidecarStatus.Idle
                }
                return@withLock Result.success(Unit)
            }
            if (_ytmSidecarStatus.value == YtmSidecarStatus.Ready && ytmSidecar.isAlive()) {
                monitorBundledYtm(epoch)
                return@withLock Result.success(Unit)
            }
            _ytmSidecarStatus.value = YtmSidecarStatus.Starting
            stopBundledYtm(h)
            refreshPluginsNow(h)
            val credential = ytmSidecar.start { ytmCurrent(epoch) }
            if (!ytmCurrent(epoch)) throw CancellationException("Sidecar startup cancelled")
            val descriptor = ytmSidecar.descriptorDirectory(credential)
            h.installPluginFromPathJson(descriptor.absolutePath)
            // Installation may replace the prior directory. Publish the exact
            // verified bearer only afterwards and keep the plugin off until
            // its new origin and credential are both ready.
            disableBundledYtmCore(h)
            if (!ytmCurrent(epoch)) throw CancellationException("Sidecar startup cancelled")
            ytmSidecar.publishCoreCredential(credential)
            if (!ytmCurrent(epoch)) throw CancellationException("Sidecar startup cancelled")
            h.setPluginConfigJson(YtmSidecarManager.PLUGIN_ID, true, localYtmConfig(credential.origin).toString())
            if (!ytmCurrent(epoch) || !ytmSidecar.isAlive()) throw CancellationException("Sidecar startup cancelled")
            // Unlike public health, this protected local call proves that the
            // core found the mirrored credential at the exact manifest origin.
            val auth = JSONObject(h.pluginAuthStatusJson(YtmSidecarManager.PLUGIN_ID))
            check(auth.opt("authenticated") is Boolean)
            if (!ytmCurrent(epoch) || !ytmSidecar.isAlive()) throw CancellationException("Sidecar startup cancelled")
            refreshPluginsNow(h)
            _ytmSidecarStatus.value = YtmSidecarStatus.Ready
            monitorBundledYtm(epoch)
            Result.success(Unit)
        } catch (cancelled: CancellationException) {
            runCatching { stopBundledYtm(h) }
            runCatching { refreshPluginsNow(h) }
            if (ytmGeneration.get() != epoch || ytmShuttingDown) Result.success(Unit) else {
                _ytmSidecarStatus.value = YtmSidecarStatus.Unavailable
                throw cancelled
            }
        } catch (_: Exception) {
            // Do not forward process/network/credential exception details to UI or logs.
            runCatching { stopBundledYtm(h) }
            runCatching { refreshPluginsNow(h) }
            if (ytmGeneration.get() == epoch) _ytmSidecarStatus.value = YtmSidecarStatus.Unavailable
            Result.failure(IllegalStateException("YouTube Music local no está disponible. Vuelve a intentarlo."))
        }
    }

    private suspend fun bundledYtmInfo(enabled: Boolean): Result<PluginInfoUi> =
        setBundledYtmEnabled(enabled).mapCatching {
            _plugins.value.firstOrNull { it.id == YtmSidecarManager.PLUGIN_ID }
                ?: error("YouTube Music local estará disponible al conectar Internet.")
        }

    suspend fun installPlugin(url: String, sha256: String? = null): Result<PluginInfoUi> =
        runCore { h ->
            val raw = h.installPluginFromUrlJson(url.trim(), sha256?.trim()?.takeIf(String::isNotEmpty))
            val installed = JSONObject(raw).toPluginInfoUi()
            refreshPluginsNow(h)
            installed
        }.onSuccess {
            Log.i(TAG, "Installed plugin from URL: ${it.id} v${it.version}")
            scheduleWarmArtistPhotos(force = true)
        }.onFailure { err ->
            Log.w(TAG, "installPlugin failed for $url", err)
        }

    suspend fun uninstallPlugin(pluginId: String): Result<Unit> {
        if (pluginId == YtmSidecarManager.PLUGIN_ID && ownsBundledYtm()) {
            val stopped = setBundledYtmEnabled(false)
            if (stopped.isFailure) return stopped
        }
        return runCore { h ->
            h.uninstallPlugin(pluginId)
            refreshPluginsNow(h)
        }
    }

    suspend fun setPluginConfig(
        pluginId: String,
        enabled: Boolean,
        config: JSONObject = JSONObject(),
    ): Result<PluginInfoUi> {
        if (pluginId == YtmSidecarManager.PLUGIN_ID && (bundledYtmAvailable || ownsBundledYtm())) {
            return bundledYtmInfo(enabled)
        }
        return runCore { h ->
        val raw = h.setPluginConfigJson(pluginId, enabled, config.toString())
        val updated = JSONObject(raw).toPluginInfoUi()
        refreshPluginsNow(h)
        updated
    }.onSuccess {
        if (enabled) scheduleWarmArtistPhotos(force = true)
    }
    }

    suspend fun searchPlugin(
        pluginId: String,
        query: String,
        kind: String = "track",
        page: Int = 0,
    ): Result<List<PluginSearchItemUi>> = runCore { h ->
        parsePluginSearchItems(h.searchPluginJson(pluginId, query, kind, page.coerceAtLeast(0).toUInt()))
    }

    suspend fun playPluginTrack(pluginId: String, item: PluginSearchItemUi): Result<PlayerSnapshot> =
        runCore { h ->
            val snap = parsePlayerSnapshot(
                h.playPluginTrack(
                    pluginId = pluginId,
                    remoteId = item.remoteId,
                    title = item.title,
                    artist = item.artistLine,
                    album = item.album,
                    durationMs = item.durationMs.coerceAtLeast(0L),
                    artworkUrl = item.artworkUrl,
                ),
            )
            _player.value = snap
            refreshQueueNow(h)
            snap
        }

    suspend fun downloadPluginTrack(pluginId: String, item: PluginSearchItemUi): Result<Boolean> =
        runCore { h ->
            val raw = h.downloadPluginTrackJson(
                pluginId = pluginId,
                remoteId = item.remoteId,
                title = item.title,
                artist = item.artistLine,
                album = item.album,
                durationMs = item.durationMs.coerceAtLeast(0L),
                artworkUrl = item.artworkUrl,
            )
            refreshLibraryNow(h)
            refreshJobsNow(h)
            JSONObject(raw).optBoolean("reusedExisting")
        }

    suspend fun importPluginPlaylist(pluginId: String, remoteId: String): Result<String> =
        runCore { h ->
            val raw = h.importPluginPlaylistJson(pluginId, remoteId)
            refreshLibraryNow(h)
            JSONObject(raw).optString("playlistName").ifBlank { "Playlist" }
        }

    suspend fun importPluginLikes(pluginId: String): Result<Pair<Int, Int>> =
        runCore { h ->
            val raw = h.importPluginLikesJson(pluginId)
            refreshLibraryNow(h)
            val obj = JSONObject(raw)
            obj.optInt("lovedLocal") to obj.optInt("remoteOnly")
        }

    suspend fun setPluginRegistries(urls: List<String>): Result<AppUiSettings> =
        patchSettings(JSONObject().put("pluginRegistries", JSONArray(urls)))
            .also { result ->
                if (result.isSuccess) {
                    fetchMarketplace()
                }
            }

    suspend fun bundledPlugins(): Result<List<JSONObject>> = runCore { h ->
        val arr = JSONArray(h.pluginsBundledCatalogJson())
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }.onFailure { err ->
        Log.w(TAG, "bundledPlugins failed", err)
    }

    suspend fun installBundledPlugin(pluginId: String): Result<PluginInfoUi> {
        if (pluginId.trim() == YtmSidecarManager.PLUGIN_ID && bundledYtmAvailable) return bundledYtmInfo(true)
        return runCore { h ->
        val info = JSONObject(h.installBundledPluginJson(pluginId.trim())).toPluginInfoUi()
        refreshPluginsNow(h)
        info
    }.onSuccess {
        Log.i(TAG, "Installed bundled plugin: ${it.id} v${it.version}")
        scheduleWarmArtistPhotos(force = true)
    }.onFailure { err ->
        Log.w(TAG, "installBundledPlugin failed for '$pluginId'", err)
    }
    }

    suspend fun installPluginFromPath(path: String): Result<PluginInfoUi> = runCore { h ->
        val info = JSONObject(h.installPluginFromPathJson(path)).toPluginInfoUi()
        refreshPluginsNow(h)
        info
    }

    suspend fun pluginsCatalogue(mode: String = "open", address: String = ""): Result<JSONObject> =
        runCore { JSONObject(it.pluginsCatalogueJson(mode, address)) }
            .onFailure { err ->
                Log.w(TAG, "pluginsCatalogue(mode='$mode', address='$address') failed", err)
            }

    suspend fun installCatalogueEntry(entryJson: String): Result<PluginInfoUi> = runCore { h ->
        val info = JSONObject(h.installCatalogueEntryJson(entryJson)).toPluginInfoUi()
        refreshPluginsNow(h)
        info
    }.onSuccess {
        Log.i(TAG, "Installed catalogue plugin: ${it.id} v${it.version}")
        scheduleWarmArtistPhotos(force = true)
    }.onFailure { err ->
        Log.w(TAG, "installCatalogueEntry failed", err)
    }

    suspend fun normalizePluginRegistry(address: String): Result<String> =
        runCore { it.normalizePluginRegistry(address) }

    suspend fun connectPlugin(pluginId: String): Result<PluginInfoUi> {
        if (pluginId == YtmSidecarManager.PLUGIN_ID && (bundledYtmAvailable || ownsBundledYtm())) return bundledYtmInfo(true)
        return runCore { h ->
        val info = JSONObject(h.connectPluginJson(pluginId)).toPluginInfoUi()
        refreshPluginsNow(h)
        info
        }
    }

    suspend fun disconnectPlugin(pluginId: String): Result<PluginInfoUi> {
        if (pluginId == YtmSidecarManager.PLUGIN_ID && (bundledYtmAvailable || ownsBundledYtm())) return bundledYtmInfo(false)
        return runCore { h ->
        val info = JSONObject(h.disconnectPluginJson(pluginId)).toPluginInfoUi()
        refreshPluginsNow(h)
        info
        }
    }

    suspend fun pluginHome(pluginId: String): Result<PluginHomeFeedUi> =
        runCore { parsePluginHomeFeed(it.pluginHomeJson(pluginId)) }

    suspend fun pluginHealth(pluginId: String): Result<String> =
        runCore { JSONObject(it.pluginHealthJson(pluginId)).optString("status", "degraded") }

    suspend fun pluginAuthStatus(pluginId: String): Result<PluginAuthStatusUi> =
        runCore { parsePluginAuthStatus(it.pluginAuthStatusJson(pluginId)) }

    suspend fun pluginAuthStart(pluginId: String): Result<PluginAuthStatusUi> =
        runCore { parsePluginAuthStatus(it.pluginAuthStartJson(pluginId)) }

    suspend fun pluginAuthLogout(pluginId: String): Result<PluginAuthStatusUi> =
        runCore { parsePluginAuthStatus(it.pluginAuthLogoutJson(pluginId)) }

    suspend fun pluginUserLibraryPlaylists(
        pluginId: String,
        page: Int = 0,
    ): Result<PluginPlaylistsPageUi> = runCore {
        parsePluginPlaylistsPage(it.pluginUserLibraryJson(pluginId, "playlists", page.coerceAtLeast(0).toUInt()))
    }

    suspend fun pluginUserLibraryLikes(
        pluginId: String,
        page: Int = 0,
    ): Result<PluginTracksPageUi> = runCore {
        parsePluginTracksPage(it.pluginUserLibraryJson(pluginId, "likes", page.coerceAtLeast(0).toUInt()))
    }

    suspend fun pluginLyrics(pluginId: String, remoteId: String): Result<PluginLyricDocumentUi> =
        runCore { parsePluginLyricDocument(it.pluginLyricsJson(pluginId, remoteId)) }

    suspend fun pluginArtist(pluginId: String, remoteId: String): Result<PluginArtistDetailUi> =
        runCore { parsePluginArtistDetail(it.pluginArtistJson(pluginId, remoteId)) }

    suspend fun pluginArtistTracks(
        pluginId: String,
        remoteId: String,
        page: Int = 0,
    ): Result<PluginArtistTracksPageUi> = runCore {
        parsePluginArtistTracksPage(it.pluginArtistTracksJson(pluginId, remoteId, page.coerceAtLeast(0).toUInt()))
    }

    suspend fun pluginAlbumDetail(pluginId: String, remoteId: String): Result<PluginAlbumDetailUi> =
        runCore { parsePluginAlbumDetail(it.pluginDetailJson(pluginId, "album", remoteId)) }

    suspend fun pluginPlaylistDetail(pluginId: String, remoteId: String): Result<PluginPlaylistDetailUi> =
        runCore { parsePluginPlaylistDetail(it.pluginDetailJson(pluginId, "playlist", remoteId)) }

    suspend fun pluginRelated(pluginId: String, remoteId: String): Result<PluginRelatedUi> =
        runCore { parsePluginRelated(it.pluginDetailJson(pluginId, "related", remoteId)) }

    suspend fun pluginRadio(
        pluginId: String,
        kind: String,
        remoteId: String,
    ): Result<PluginTracksPageUi> = runCore {
        val detailKind = if (kind.startsWith("radio-")) kind else "radio-$kind"
        parsePluginTracksPage(it.pluginDetailJson(pluginId, detailKind, remoteId))
    }

    suspend fun downloadPluginAlbum(pluginId: String, remoteId: String): Result<JSONObject> =
        runCore { h ->
            val obj = JSONObject(h.downloadPluginAlbumJson(pluginId, remoteId))
            refreshLibraryNow(h)
            refreshJobsNow(h)
            obj
        }

    suspend fun importPluginSubscriptions(pluginId: String): Result<JSONObject> =
        runCore { h ->
            val obj = JSONObject(h.importPluginSubscriptionsJson(pluginId))
            refreshLibraryNow(h)
            obj
        }

    suspend fun saveRemotePlaylistTrack(
        playlistPath: String,
        name: String,
        pluginId: String,
        item: PluginSearchItemUi,
    ): Result<JSONObject> = runCore { h ->
        val obj = JSONObject(
            h.saveRemotePlaylistTrackJson(
                playlistPath = playlistPath,
                name = name,
                pluginId = pluginId,
                trackJson = item.toPluginTrackJsonObject().toString(),
            ),
        )
        refreshLibraryNow(h)
        obj
    }

    suspend fun removeRemotePlaylistTrack(playlistPath: String, uri: String): Result<Boolean> =
        runCore { h ->
            val removed = h.removeRemotePlaylistTrack(playlistPath, uri)
            refreshLibraryNow(h)
            removed
        }

    suspend fun refreshRemoteLibraryTracks(): Result<List<RemoteLibraryTrackUi>> =
        runCore { h ->
            val tracks = parseRemoteLibraryTracks(h.libraryRemoteTracksJson())
            _remoteLibraryTracks.value = tracks
            tracks
        }

    // --- Progress/effects --------------------------------------------------

    /** A single cancellable read, also used by the dock without activating audio meters. */
    internal suspend fun readProgress(): ProgressSnapshot? =
        runCore { parseProgress(it.progressJson()) }.getOrNull()

    fun setNowPlayingVisible(visible: Boolean) {
        nowPlayingVisible = visible
        if (visible) {
            refreshProgressLoop()
        } else {
            progressJob?.cancel()
            progressJob = null
            scope.launch { setMeters(false) }
        }
    }

    /** Enables audio meters while the Now Playing visualizer is active, even if bloom is off. */
    fun setVisualizerActive(active: Boolean) {
        if (visualizerActive == active) return
        visualizerActive = active
        if (nowPlayingVisible) {
            refreshProgressLoop()
        } else if (!active) {
            scope.launch { setMeters(false) }
        }
    }

    private fun refreshProgressLoop() {
        progressJob?.cancel()
        if (!nowPlayingVisible) return
        progressJob = scope.launch {
            while (isActive && nowPlayingVisible) {
                val snapshot = readProgress()
                if (!isActive || !nowPlayingVisible) break
                if (snapshot != null) _progress.value = snapshot
                setMeters(effectsActive() && snapshot?.isPlaying == true)
                delay(if (snapshot?.isPlaying == true) 50L else 500L)
            }
        }
    }

    private fun effectsActive(): Boolean {
        val s = _settings.value
        return !s.liteMode && (s.bloomIntensity != "off" || visualizerActive)
    }

    private suspend fun setMeters(enabled: Boolean) {
        if (metersEnabled == enabled) return
        metersEnabled = enabled
        runCatching { handle().setMetersEnabled(enabled) }
    }

    fun shutdown() {
        progressJob?.cancel()
        artistWarmJob?.cancel()
        synchronized(ytmIntentLock) {
            ytmShuttingDown = true
            ytmGeneration.incrementAndGet()
        }
        ytmMonitorJob?.cancel()
        scope.launch {
            ytmOperation.withLock {
                val h = core
                if (h != null && ownsBundledYtm()) runCatching { stopBundledYtm(h) }
                else runCatching { ytmSidecar.stop() }
                runCatching { h?.shutdown() }
            }
        }
    }

    private companion object {
        const val TAG = "CoreRepository"
        const val YTM_INTENT = "enabled"
        const val ARTIST_WARM_BATCH_LIMIT = 24
        const val MEDIA_ARTWORK_MAX_BYTES = 280 * 1024
        const val REMOTE_ARTWORK_MAX_BYTES = 2 * 1024 * 1024
    }
}
