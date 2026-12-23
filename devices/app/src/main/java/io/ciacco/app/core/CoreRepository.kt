package io.ciacco.app.core

import android.content.Context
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
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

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
    @Volatile private var nowPlayingVisible = false

    private var accentJob: Job? = null
    private var progressJob: Job? = null
    private var reloadJob: Job? = null
    private var metersEnabled = false

    init {
        scope.launch { bootCore() }
    }

    private suspend fun bootCore() {
        try {
            val dir = File(appContext.filesDir, "core")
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
            refreshLibraryNow(handle)
            refreshPlayerNow(handle)
            refreshQueueNow(handle)
            refreshPairingNow(handle)
            refreshJobsNow(handle)
            runCatching { refreshPluginsNow(handle) }
            _boot.value = BootState.Ready
            ready.complete(handle)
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
        _settings.value = parseAppSettings(h.settingsJson())
        refreshAccent()
    }

    private fun refreshLibraryNow(h: CoreHandle) {
        _library.value = parseLibrarySnapshot(h.librarySnapshotJson())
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
        val path = _player.value.artworkId
        val follow = _settings.value.followAlbumCoverColor
        if (!follow || path == null) {
            accentPath = null
            _coverAccent.value = null
            return
        }
        val resolved = runCatching { core?.artworkPath(path) }.getOrNull() ?: return
        if (resolved == accentPath) return
        accentPath = resolved
        accentJob?.cancel()
        accentJob = scope.launch {
            runCore { it.accentPaletteJson(resolved) }.onSuccess {
                _coverAccent.value = parseAccentPalette(it)?.accent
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

    // --- Settings ----------------------------------------------------------

    suspend fun patchSettings(patch: JSONObject): Result<AppUiSettings> =
        runCore { h ->
            val parsed = parseAppSettings(h.patchSettingsJson(patch.toString()))
            _settings.value = parsed
            // Ambient mode swaps the active volume; refresh the player snapshot now.
            refreshPlayerNow(h)
            parsed
        }

    suspend fun updateSettings(block: (JSONObject) -> Unit): Result<AppUiSettings> =
        runCore { h ->
            val root = JSONObject(_settings.value.raw.toString())
            block(root)
            parseAppSettings(h.replaceSettingsJson(root.toString()))
        }.onSuccess { _settings.value = it; refreshAccent() }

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
    }.onSuccess { _settings.value = it }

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

    suspend fun installPlugin(url: String, sha256: String? = null): Result<PluginInfoUi> =
        runCore { h ->
            val raw = h.installPluginFromUrlJson(url.trim(), sha256?.trim()?.takeIf(String::isNotEmpty))
            val installed = JSONObject(raw).toPluginInfoUi()
            refreshPluginsNow(h)
            installed
        }

    suspend fun uninstallPlugin(pluginId: String): Result<Unit> =
        runCore { h ->
            h.uninstallPlugin(pluginId)
            refreshPluginsNow(h)
        }

    suspend fun setPluginConfig(
        pluginId: String,
        enabled: Boolean,
        config: JSONObject = JSONObject(),
    ): Result<PluginInfoUi> = runCore { h ->
        val raw = h.setPluginConfigJson(pluginId, enabled, config.toString())
        val updated = JSONObject(raw).toPluginInfoUi()
        refreshPluginsNow(h)
        updated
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
        return !s.liteMode && s.bloomIntensity != "off"
    }

    private suspend fun setMeters(enabled: Boolean) {
        if (metersEnabled == enabled) return
        metersEnabled = enabled
        runCatching { handle().setMetersEnabled(enabled) }
    }

    fun shutdown() {
        progressJob?.cancel()
        scope.launch {
            runCatching { core?.shutdown() }
        }
    }
}
