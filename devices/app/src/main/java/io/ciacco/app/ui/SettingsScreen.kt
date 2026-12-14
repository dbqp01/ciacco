package io.ciacco.app.ui

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.ArrowDropDown
import androidx.compose.material.icons.rounded.CameraAlt
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Notifications
import androidx.compose.material.icons.rounded.QrCode
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.BuildConfig
import io.ciacco.app.CiaccoApplication
import io.ciacco.app.R
import io.ciacco.app.core.DiscoveredServer
import io.ciacco.app.core.JobInfo
import io.ciacco.app.core.PluginInfoUi
import io.ciacco.app.core.RemoteNowPlaying
import io.ciacco.app.core.SyncState
import io.ciacco.app.ffi.coreVersion
import io.ciacco.app.sync.SyncForegroundService
import io.ciacco.app.sync.SyncScheduler
import io.ciacco.app.ui.theme.CiaccoAccents
import io.ciacco.app.ui.theme.LocalReducedMotion
import io.ciacco.app.ui.theme.onColorFor
import io.ciacco.app.ui.theme.parseAccent
import io.ciacco.app.update.UpdateInfo
import java.io.File
import java.text.DateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

private val defaultControls = listOf("shuffle", "previous", "play", "next", "repeat", "volume")
private val controlLabels = listOf(
    "shuffle" to "Aleatorio",
    "previous" to "Anterior",
    "play" to "Reproducir / pausa",
    "next" to "Siguiente",
    "repeat" to "Repetir",
    "volume" to "Volumen",
)

@Composable
fun SettingsScreen(onOpenQr: () -> Unit, onOpenSearch: () -> Unit) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val access = LocalLibraryAccess.current
    val library by repository.library.collectAsStateWithLifecycle()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val jobs by repository.jobs.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    val syncState by repository.syncState.collectAsStateWithLifecycle()
    val plugins by repository.plugins.collectAsStateWithLifecycle()
    val marketplace by repository.marketplace.collectAsStateWithLifecycle()
    val marketplaceLoading by repository.marketplaceLoading.collectAsStateWithLifecycle()
    val marketplaceError by repository.marketplaceError.collectAsStateWithLifecycle()

    var registryInput by remember { mutableStateOf("") }
    var pluginUrlInput by remember { mutableStateOf("") }
    var installingPlugin by remember { mutableStateOf(false) }
    var configTarget by remember { mutableStateOf<PluginInfoUi?>(null) }
    LaunchedEffect(Unit) {
        if (marketplace.isEmpty() && !marketplaceLoading) {
            repository.fetchMarketplace()
        }
    }
    val remoteState by repository.remote.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val prefs = repository.prefs
    val updater = remember { (context.applicationContext as CiaccoApplication).container.updater }

    var coreVersionText by remember { mutableStateOf("…") }
    LaunchedEffect(Unit) {
        coreVersionText = withContext(Dispatchers.IO) {
            runCatching { coreVersion() }.getOrDefault("?")
        }
    }

    var notificationsGranted by remember {
        mutableStateOf(NotificationManagerCompat.from(context).areNotificationsEnabled())
    }
    val notificationLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) {
        notificationsGranted = NotificationManagerCompat.from(context).areNotificationsEnabled()
    }
    var cameraGranted by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }
    val cameraLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { cameraGranted = it }

    var crossfade by remember(settings.crossfadeSeconds) {
        mutableFloatStateOf(settings.crossfadeSeconds.toFloat())
    }
    var fontSp by remember { mutableFloatStateOf(prefs.lyricsFontSp.toFloat()) }
    var highContrast by remember { mutableStateOf(prefs.lyricsHighContrast) }

    var scheduleEnabled by remember { mutableStateOf(prefs.syncScheduleEnabled) }
    var scheduleTime by remember {
        mutableStateOf(String.format(Locale.ROOT, "%02d:%02d", prefs.syncHour, prefs.syncMinute))
    }
    var timeDialog by remember { mutableStateOf(false) }
    var manualUrl by remember(pairing?.url) { mutableStateOf(pairing?.url.orEmpty()) }
    var manualToken by remember(pairing?.token) { mutableStateOf(pairing?.token.orEmpty()) }
    var pairingBusy by remember { mutableStateOf(false) }
    var forgetting by remember { mutableStateOf(false) }
    var discovering by remember { mutableStateOf(false) }
    var discovered by remember { mutableStateOf(emptyList<DiscoveredServer>()) }
    var mirrorRoot by remember { mutableStateOf<String?>(null) }

    var checkingUpdate by remember { mutableStateOf(false) }
    var updateInfo by remember { mutableStateOf<UpdateInfo?>(null) }
    var downloading by remember { mutableStateOf(false) }
    var downloadProgress by remember { mutableStateOf(0f) }
    var downloadedApk by remember { mutableStateOf<File?>(null) }

    LaunchedEffect(pairing) {
        mirrorRoot = repository.syncMirrorRoot().getOrNull()
        if (pairing != null) repository.remoteNowPlaying()
    }

    fun pairWith(url: String, token: String?) {
        if (url.isBlank() || pairingBusy) return
        pairingBusy = true
        scope.launch {
            repository.pair(url.trim(), token?.trim()?.takeIf(String::isNotBlank))
                .onSuccess {
                    SyncScheduler(context).scheduleIfEnabled()
                    repository.notify("Emparejado con ${it.remoteUrl ?: it.url}")
                    manualUrl = it.url
                    manualToken = it.token
                }
                .onFailure { repository.notify(it.message ?: "No se pudo emparejar") }
            pairingBusy = false
        }
    }

    fun refreshRemote() {
        scope.launch { repository.remoteNowPlaying() }
    }

    fun checkUpdate() {
        if (checkingUpdate) return
        checkingUpdate = true
        updateInfo = null
        downloadedApk = null
        scope.launch {
            updater.check()
                .onSuccess {
                    updateInfo = it
                    if (it == null) repository.notify("Ya estás en la última versión")
                }
                .onFailure { repository.notify(it.message ?: "No se pudo comprobar") }
            checkingUpdate = false
        }
    }

    fun downloadUpdate(info: UpdateInfo) {
        if (downloading) return
        downloading = true
        downloadProgress = 0f
        scope.launch {
            updater.download(info) { done, total ->
                if (total > 0) downloadProgress = (done.toFloat() / total).coerceIn(0f, 1f)
            }.onSuccess {
                downloadedApk = it
                repository.notify("APK descargado")
            }.onFailure {
                repository.notify(it.message ?: "No se pudo descargar el APK")
            }
            downloading = false
        }
    }

    val listState = rememberLazyListState()
    val reducedMotion = LocalReducedMotion.current
    val focus = LocalFocusManager.current
    var sectionsOpen by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize()) {
        val rows = SettingsRows().apply {
            // --- Appearance -------------------------------------------------
            section(R.string.settings_appearance)
            item {
                SettingsBlock {
                    Text(stringResource(R.string.settings_theme), style = MaterialTheme.typography.titleSmall)
                    Spacer(Modifier.height(8.dp))
                    FlowRow(
                        modifier = Modifier.fillMaxWidth().selectableGroup(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(
                            "dark" to stringResource(R.string.theme_dark),
                            "light" to stringResource(R.string.theme_light),
                            "system" to stringResource(R.string.theme_system),
                        ).forEach { (key, label) ->
                            ChoiceBox(
                                label = label,
                                selected = settings.theme == key,
                                onClick = {
                                    scope.launch {
                                        repository.updateSettings { it.put("theme", key) }
                                    }
                                },
                            )
                        }
                    }
                }
            }
            item {
                SettingsBlock {
                    Text(stringResource(R.string.settings_accent), style = MaterialTheme.typography.titleSmall)
                    Spacer(Modifier.height(10.dp))
                    AccentPalette(settings.accentColor) { hex ->
                        scope.launch {
                            repository.updateSettings { it.put("accentColor", hex) }
                        }
                    }
                    if (settings.followAlbumCoverColor) {
                        Text(
                            text = "Este color se usa cuando la portada no ofrece un acento.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Spacer(Modifier.height(10.dp))
                    SettingSwitch(
                        title = stringResource(R.string.settings_follow_cover),
                        checked = settings.followAlbumCoverColor,
                        onCheckedChange = { value ->
                            scope.launch {
                                repository.updateSettings {
                                    it.put("followAlbumCoverColor", value)
                                }
                            }
                        },
                    )
                    SettingSwitch(
                        title = stringResource(R.string.settings_reduced_motion),
                        checked = settings.reducedMotion,
                        onCheckedChange = { value ->
                            scope.launch {
                                repository.updateSettings { it.put("reducedMotion", value) }
                            }
                        },
                    )
                }
            }
            item {
                SettingsBlock {
                    Text(stringResource(R.string.settings_effects), style = MaterialTheme.typography.titleSmall)
                    Spacer(Modifier.height(8.dp))
                    FlowRow(
                        modifier = Modifier.fillMaxWidth().selectableGroup(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(
                            "bokeh" to stringResource(R.string.effects_bokeh),
                            "lava" to stringResource(R.string.effects_lava),
                            "rorschach" to stringResource(R.string.effects_rorschach),
                        ).forEach { (key, label) ->
                            ChoiceBox(
                                label = label,
                                selected = settings.bloomStyle == key,
                                onClick = {
                                    scope.launch {
                                        repository.updateSettings { it.put("bloomStyle", key) }
                                    }
                                },
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    FlowRow(
                        modifier = Modifier.fillMaxWidth().selectableGroup(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(
                            "off" to stringResource(R.string.effects_off),
                            "subtle" to stringResource(R.string.effects_subtle),
                            "intense" to stringResource(R.string.effects_intense),
                        ).forEach { (key, label) ->
                            ChoiceBox(
                                label = label,
                                selected = settings.bloomIntensity == key,
                                onClick = {
                                    scope.launch {
                                        repository.updateSettings { it.put("bloomIntensity", key) }
                                    }
                                },
                            )
                        }
                    }
                    SettingSwitch(
                        title = stringResource(R.string.settings_lite_mode),
                        subtitle = stringResource(R.string.effects_lite_hint),
                        checked = settings.liteMode,
                        onCheckedChange = { value ->
                            scope.launch {
                                repository.updateSettings { it.put("liteMode", value) }
                            }
                        },
                    )
                }
            }

            // --- Playback ---------------------------------------------------
            section(R.string.settings_playback)
            item {
                SettingsBlock {
                    SettingSwitch(
                        title = stringResource(R.string.settings_gapless),
                        checked = settings.gaplessPlayback,
                        onCheckedChange = { value ->
                            scope.launch {
                                repository.updateSettings {
                                    it.put("gaplessPlayback", value)
                                }
                            }
                        },
                    )
                    SettingSwitch(
                        title = stringResource(R.string.settings_ambient_mode),
                        subtitle = stringResource(R.string.settings_ambient_hint),
                        checked = settings.ambientMode,
                        onCheckedChange = { value ->
                            scope.launch {
                                repository.patchSettings(
                                    JSONObject().put("ambientMode", value),
                                ).onFailure {
                                    repository.notify(it.message ?: "No se guardó el modo ambiente")
                                }
                            }
                        },
                    )
                    Text(
                        text = "${stringResource(R.string.settings_crossfade)}: ${crossfade.roundToInt()} s",
                        style = MaterialTheme.typography.titleSmall,
                        modifier = Modifier.padding(top = 8.dp),
                    )
                    Slider(
                        value = crossfade,
                        onValueChange = { crossfade = it },
                        valueRange = 0f..12f,
                        steps = 11,
                        onValueChangeFinished = {
                            scope.launch {
                                repository.updateSettings {
                                    it.put("crossfadeSeconds", crossfade.roundToInt())
                                }
                            }
                        },
                    )
                    Text(
                        text = stringResource(R.string.settings_replaygain),
                        style = MaterialTheme.typography.titleSmall,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                    Spacer(Modifier.height(8.dp))
                    FlowRow(
                        modifier = Modifier.fillMaxWidth().selectableGroup(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(
                            "off" to "Off",
                            "track" to "Pista",
                            "album" to "Álbum",
                        ).forEach { (key, label) ->
                            ChoiceBox(
                                label = label,
                                selected = settings.replayGainMode == key,
                                onClick = {
                                    scope.launch {
                                        repository.updateSettings {
                                            it.put("replayGainMode", key)
                                        }
                                    }
                                },
                            )
                        }
                    }
                }
            }
            item {
                SettingsBlock {
                    Text(
                        stringResource(R.string.settings_controls),
                        style = MaterialTheme.typography.titleSmall,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = "Elige qué aparece en la fila de transporte.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    val active = settings.controlsLayout.ifEmpty { defaultControls }
                    controlLabels.forEach { (id, label) ->
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 48.dp)
                                .toggleable(
                                    value = id in active || id == "play",
                                    enabled = id != "play",
                                    role = Role.Checkbox,
                                    onValueChange = { checked ->
                                        val next = if (checked) active + id else active - id
                                        scope.launch {
                                            repository.updateSettings { it.put("controlsLayout", JSONArray(next)) }
                                        }
                                    },
                                )
                                .padding(vertical = 2.dp),
                        ) {
                            Checkbox(
                                checked = id in active || id == "play",
                                onCheckedChange = null,
                                enabled = id != "play",
                            )
                            Spacer(Modifier.width(12.dp))
                            Text(label, style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
            }

            // --- Lyrics -----------------------------------------------------
            section(R.string.settings_lyrics)
            item {
                SettingsBlock {
                    SettingSwitch(
                        title = stringResource(R.string.settings_download_lyrics),
                        checked = settings.downloadLyricsOnline,
                        onCheckedChange = { value ->
                            scope.launch {
                                repository.updateSettings {
                                    it.put("downloadLyricsOnline", value)
                                }
                            }
                        },
                    )
                    SettingSwitch(
                        title = stringResource(R.string.settings_save_lrc),
                        checked = settings.saveLyricsToLrc,
                        onCheckedChange = { value ->
                            scope.launch {
                                repository.updateSettings {
                                    it.put("saveLyricsToLrc", value)
                                }
                            }
                        },
                    )
                    SettingSwitch(
                        title = stringResource(R.string.settings_karaoke),
                        checked = settings.karaokeHeuristic,
                        onCheckedChange = { value ->
                            scope.launch {
                                repository.updateSettings {
                                    it.put("karaokeHeuristic", value)
                                }
                            }
                        },
                    )
                    Text(
                        text = "Tamaño de letra: ${fontSp.roundToInt()} sp",
                        style = MaterialTheme.typography.titleSmall,
                        modifier = Modifier.padding(top = 8.dp),
                    )
                    Slider(
                        value = fontSp,
                        onValueChange = { fontSp = it },
                        valueRange = 16f..40f,
                        steps = 23,
                        onValueChangeFinished = { prefs.lyricsFontSp = fontSp.roundToInt() },
                    )
                    SettingSwitch(
                        title = "Alto contraste en letras",
                        checked = highContrast,
                        onCheckedChange = {
                            highContrast = it
                            prefs.lyricsHighContrast = it
                        },
                    )
                    Text(
                        text = stringResource(R.string.lyrics_align_hint),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }
            }

            // --- Library ----------------------------------------------------
            section(R.string.settings_library)
            item {
                SettingsBlock {
                    Text(
                        text = pluralStringResource(
                            R.plurals.track_count_plural,
                            library.tracks.size,
                            library.tracks.size,
                        ) + " · " + pluralStringResource(
                            R.plurals.album_count_plural,
                            library.albums.size,
                            library.albums.size,
                        ) + " · ${library.artists.size} artistas · ${library.genres.size} géneros",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(8.dp))
                    library.folders.forEach { folder ->
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                        ) {
                            Icon(
                                Icons.Rounded.Folder,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(18.dp),
                            )
                            Spacer(Modifier.width(10.dp))
                            Text(
                                folder.path,
                                style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.weight(1f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            IconButton(onClick = {
                                scope.launch {
                                    repository.removeFolder(folder.id)
                                        .onFailure {
                                            repository.notify(it.message ?: "No se pudo quitar")
                                        }
                                }
                            }) {
                                Icon(
                                    Icons.Rounded.Delete,
                                    contentDescription = stringResource(R.string.action_remove),
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        TextButton(onClick = access.requestAndScan) {
                            Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(stringResource(R.string.action_add_music_folder))
                        }
                        TextButton(onClick = {
                            scope.launch {
                                repository.scanLibrary()
                                    .onSuccess { repository.notify("Biblioteca escaneada: $it pistas") }
                                    .onFailure {
                                        repository.notify(it.message ?: "No se pudo escanear")
                                    }
                            }
                        }) {
                            Icon(Icons.Rounded.Search, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(stringResource(R.string.action_scan_library))
                        }
                    }
                    TextButton(onClick = {
                        scope.launch {
                            repository.analyzeLibrary(force = true)
                                .onSuccess { repository.notify("Análisis DSP iniciado") }
                                .onFailure {
                                    repository.notify(it.message ?: "No se pudo analizar")
                                }
                        }
                    }) {
                        Text(stringResource(R.string.action_analyze_library))
                    }
                }
            }
            if (jobs.isNotEmpty()) {
                item {
                    SettingsBlock {
                        Text(
                            stringResource(R.string.settings_analysis),
                            style = MaterialTheme.typography.titleSmall,
                        )
                        jobs.take(8).forEach { job -> JobRow(job = job, onCancel = repository::cancelJob) }
                    }
                }
            }

            // --- Plugins & Marketplace -------------------------------------
            section(R.string.settings_plugins)
            item {
                SettingsBlock {
                    Text("Catálogos (registry.json)", style = MaterialTheme.typography.titleSmall)
                    Spacer(Modifier.height(6.dp))
                    if (settings.pluginRegistries.isEmpty()) {
                        Text(
                            text = "Sin catálogos configurados. Añade la URL estática de un registry.json.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else {
                        settings.pluginRegistries.forEach { regUrl ->
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = regUrl,
                                    style = MaterialTheme.typography.bodySmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                                IconButton(
                                    onClick = {
                                        val next = settings.pluginRegistries.filterNot { it == regUrl }
                                        scope.launch { repository.setPluginRegistries(next) }
                                    },
                                ) {
                                    Icon(Icons.Rounded.Delete, contentDescription = "Quitar catálogo")
                                }
                            }
                        }
                    }
                    Spacer(Modifier.height(6.dp))
                    OutlinedTextField(
                        value = registryInput,
                        onValueChange = { registryInput = it },
                        label = { Text("https://ejemplo.org/registry.json") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(6.dp),
                    )
                    Spacer(Modifier.height(6.dp))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(
                            onClick = {
                                val clean = registryInput.trim()
                                if (clean.isNotEmpty()) {
                                    val next = (settings.pluginRegistries + clean).distinct()
                                    scope.launch {
                                        repository.setPluginRegistries(next)
                                            .onSuccess { registryInput = "" }
                                            .onFailure { repository.notify(it.message ?: "URL no válida") }
                                    }
                                }
                            },
                            enabled = registryInput.isNotBlank(),
                        ) {
                            Text("Añadir catálogo")
                        }
                        TextButton(
                            onClick = { scope.launch { repository.fetchMarketplace() } },
                            enabled = !marketplaceLoading,
                        ) {
                            Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(if (marketplaceLoading) "Actualizando…" else "Actualizar")
                        }
                    }

                    Spacer(Modifier.height(14.dp))
                    Text("Instalar por URL directa", style = MaterialTheme.typography.titleSmall)
                    Spacer(Modifier.height(6.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedTextField(
                            value = pluginUrlInput,
                            onValueChange = { pluginUrlInput = it },
                            label = { Text("URL .zip o manifest.json") },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                            shape = RoundedCornerShape(6.dp),
                        )
                        Button(
                            onClick = {
                                val clean = pluginUrlInput.trim()
                                if (clean.isNotEmpty() && !installingPlugin) {
                                    installingPlugin = true
                                    scope.launch {
                                        repository.installPlugin(clean)
                                            .onSuccess {
                                                pluginUrlInput = ""
                                                repository.notify("Plugin instalado: ${it.name}")
                                            }
                                            .onFailure { repository.notify(it.message ?: "No se pudo instalar") }
                                        installingPlugin = false
                                    }
                                }
                            },
                            enabled = pluginUrlInput.isNotBlank() && !installingPlugin,
                        ) {
                            Text("Instalar")
                        }
                    }

                    Spacer(Modifier.height(14.dp))
                    Text("Plugins instalados", style = MaterialTheme.typography.titleSmall)
                    Spacer(Modifier.height(6.dp))
                    if (plugins.isEmpty()) {
                        Text(
                            text = "No hay plugins instalados todavía.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else {
                        plugins.forEach { plugin ->
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(Modifier.weight(1f).padding(end = 8.dp)) {
                                    Text(
                                        text = "${plugin.name} · v${plugin.version} [${plugin.runtime}]",
                                        style = MaterialTheme.typography.bodyMedium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    val sub = listOfNotNull(
                                        plugin.capabilities.joinToString(" · ").takeIf { it.isNotEmpty() },
                                        plugin.allowedDomains.joinToString(", ").takeIf { it.isNotEmpty() },
                                    ).joinToString(" · ")
                                    if (sub.isNotEmpty()) {
                                        Text(
                                            text = sub,
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                                Switch(
                                    checked = plugin.enabled,
                                    onCheckedChange = { checked ->
                                        scope.launch {
                                            repository.setPluginConfig(plugin.id, checked)
                                                .onFailure { repository.notify(it.message ?: "Error al cambiar estado") }
                                        }
                                    },
                                )
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                if (plugin.configSchema.isNotEmpty()) {
                                    TextButton(onClick = { configTarget = plugin }) {
                                        Text("Configurar")
                                    }
                                }
                                if (plugin.enabled && "import_likes" in plugin.capabilities) {
                                    TextButton(onClick = {
                                        scope.launch {
                                            repository.importPluginLikes(plugin.id)
                                                .onSuccess { (loved, remote) ->
                                                    repository.notify("Me gusta: $loved locales, $remote remotos")
                                                }
                                                .onFailure { repository.notify(it.message ?: "Error al importar") }
                                        }
                                    }) {
                                        Text("Importar Me gusta")
                                    }
                                }
                                TextButton(onClick = {
                                    scope.launch {
                                        repository.uninstallPlugin(plugin.id)
                                            .onSuccess {
                                                repository.notify("Plugin desinstalado")
                                            }
                                            .onFailure { repository.notify(it.message ?: "No se pudo desinstalar") }
                                    }
                                }) {
                                    Text("Desinstalar")
                                }
                            }
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        }
                    }

                    if (plugins.any { it.enabled && "search" in it.capabilities }) {
                        TextButton(onClick = onOpenSearch) { Text("Explorar fuentes en Buscar") }
                    }

                    Spacer(Modifier.height(14.dp))
                    Text("Catálogo (Marketplace)", style = MaterialTheme.typography.titleSmall)
                    Spacer(Modifier.height(6.dp))
                    if (marketplaceLoading) {
                        CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                    }
                    marketplaceError?.let { err ->
                        Text(err, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                    }
                    if (!marketplaceLoading && marketplace.isEmpty()) {
                        Text(
                            text = "Sin plugins en catálogo.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else {
                        marketplace.forEach { entry ->
                            val isInstalled = plugins.any { it.id == entry.id }
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(Modifier.weight(1f).padding(end = 8.dp)) {
                                    Text(
                                        text = "${entry.name} · v${entry.version}",
                                        style = MaterialTheme.typography.bodyMedium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    if (entry.description.isNotBlank()) {
                                        Text(
                                            text = entry.description,
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    if (entry.capabilities.isNotEmpty()) {
                                        Text(
                                            text = entry.capabilities.joinToString(" · "),
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.primary,
                                        )
                                    }
                                }
                                Button(
                                    onClick = {
                                        if (!installingPlugin) {
                                            installingPlugin = true
                                            scope.launch {
                                                repository.installPlugin(entry.downloadUrl, entry.sha256)
                                                    .onSuccess { repository.notify("Instalado: ${it.name}") }
                                                    .onFailure { repository.notify(it.message ?: "Error al instalar") }
                                                installingPlugin = false
                                            }
                                        }
                                    },
                                    enabled = !isInstalled && !installingPlugin,
                                ) {
                                    Text(if (isInstalled) "Instalado" else "Instalar")
                                }
                            }
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        }
                    }
                }
            }

            // --- Sync -------------------------------------------------------
            section(R.string.settings_sync)
            item {
                SettingsBlock {
                    Text(
                        text = if (pairing == null) stringResource(R.string.sync_not_paired)
                        else stringResource(R.string.sync_pairing_ok, pairing!!.remoteUrl ?: pairing!!.url),
                        style = MaterialTheme.typography.titleSmall,
                    )
                    if (pairing != null) {
                        Text(
                            pairing!!.url,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (prefs.lastSyncAt > 0) {
                            Text(
                                "Última sync: ${
                                    DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT)
                                        .format(Date(prefs.lastSyncAt))
                                }",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    when (val state = syncState) {
                        is SyncState.Running -> {
                            Spacer(Modifier.height(6.dp))
                            Text(
                                text = if (state.total > 0) {
                                    stringResource(
                                        R.string.sync_running,
                                        state.current.toInt(),
                                        state.total.toInt(),
                                    )
                                } else {
                                    stringResource(R.string.sync_preparing)
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.primary,
                            )
                        }
                        is SyncState.Failed -> Text(
                            state.message,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.error,
                        )
                        is SyncState.Done -> Text(
                            stringResource(
                                R.string.sync_done,
                                state.result.copied,
                                state.result.skipped,
                                state.result.deleted,
                            ),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        SyncState.Idle -> Unit
                    }
                    prefs.lastSyncError?.let {
                        Text(
                            it,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.error,
                        )
                    }
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        TextButton(onClick = onOpenQr) {
                            Icon(Icons.Rounded.QrCode, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(stringResource(R.string.action_scan_qr))
                        }
                        if (pairing != null) {
                            TextButton(onClick = {
                                SyncForegroundService.startSync(context)
                            }) {
                                Icon(Icons.Rounded.Sync, contentDescription = null, modifier = Modifier.size(18.dp))
                                Spacer(Modifier.width(4.dp))
                                Text(stringResource(R.string.action_sync_now))
                            }
                            TextButton(onClick = repository::cancelSync) {
                                Text(stringResource(R.string.action_cancel_sync))
                            }
                        }
                    }
                    if (pairing != null) {
                        TextButton(onClick = { forgetting = true }) {
                            Text(stringResource(R.string.action_forget_pairing))
                        }
                    }
                }
            }
            item {
                SettingsBlock {
                    Text(stringResource(R.string.settings_sync_manual), style = MaterialTheme.typography.titleSmall)
                    Spacer(Modifier.height(6.dp))
                    OutlinedTextField(
                        value = manualUrl,
                        onValueChange = { manualUrl = it },
                        label = { Text("URL (http://IP:puerto)") },
                        singleLine = true,
                        shape = RoundedCornerShape(6.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(6.dp))
                    OutlinedTextField(
                        value = manualToken,
                        onValueChange = { manualToken = it },
                        label = { Text(stringResource(R.string.settings_sync_token)) },
                        singleLine = true,
                        shape = RoundedCornerShape(6.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            onClick = { pairWith(manualUrl, manualToken) },
                            enabled = manualUrl.isNotBlank() && !pairingBusy,
                            shape = RoundedCornerShape(6.dp),
                        ) {
                            if (pairingBusy) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(16.dp),
                                    strokeWidth = 2.dp,
                                    color = MaterialTheme.colorScheme.onPrimary,
                                )
                            } else {
                                Text("Emparejar")
                            }
                        }
                        TextButton(
                            onClick = {
                                discovering = true
                                scope.launch {
                                    repository.discover().onSuccess { discovered = it }
                                        .onFailure {
                                            repository.notify(it.message ?: "No se encontró el PC")
                                        }
                                    discovering = false
                                }
                            },
                            enabled = !discovering,
                        ) {
                            Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(if (discovering) "Buscando…" else "Buscar en la red")
                        }
                    }
                    discovered.forEach { server ->
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(Modifier.weight(1f)) {
                                Text(server.name, style = MaterialTheme.typography.bodyMedium)
                                Text(
                                    server.url,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            TextButton(onClick = { pairWith(server.url, server.token) }) {
                                Text("Emparejar")
                            }
                        }
                    }
                }
            }
            item {
                SettingsBlock {
                    SettingSwitch(
                        title = stringResource(R.string.settings_sync_schedule_enabled),
                        subtitle = stringResource(R.string.settings_sync_schedule),
                        checked = scheduleEnabled,
                        onCheckedChange = { value ->
                            scheduleEnabled = value
                            SyncScheduler(context).update(value, prefs.syncHour, prefs.syncMinute)
                        },
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { timeDialog = true }
                            .padding(vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = stringResource(R.string.settings_sync_time),
                            style = MaterialTheme.typography.bodyLarge,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            scheduleTime,
                            style = MaterialTheme.typography.titleMedium,
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                    Text(
                        text = "Solo con red y batería suficiente. Si falta espacio, la sync se pausa y avisa.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = "Espejo: ${mirrorRoot ?: "…"}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "Espacio libre: ${formatBytes(context.filesDir.usableSpace)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            if (pairing != null) {
                item {
                    SettingsBlock {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                stringResource(R.string.settings_sync_remote),
                                style = MaterialTheme.typography.titleSmall,
                                modifier = Modifier.weight(1f),
                            )
                            IconButton(onClick = ::refreshRemote) {
                                Icon(Icons.Rounded.Refresh, contentDescription = stringResource(R.string.action_refresh))
                            }
                        }
                        RemoteControls(
                            remote = remoteState,
                            onAction = { action -> repository.remoteControl(action) },
                        )
                    }
                }
            }

            // --- Permissions ------------------------------------------------
            section(R.string.settings_permissions)
            item {
                SettingsBlock {
                    PermissionRow(
                        title = stringResource(R.string.settings_media_permission),
                        granted = access.granted,
                        onRequest = access.requestAndScan,
                    )
                    PermissionRow(
                        title = stringResource(R.string.settings_notification_permission),
                        granted = notificationsGranted,
                        onRequest = {
                            if (Build.VERSION.SDK_INT >= 33) {
                                notificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                            }
                        },
                    )
                    PermissionRow(
                        title = stringResource(R.string.settings_camera_permission),
                        granted = cameraGranted,
                        onRequest = { cameraLauncher.launch(Manifest.permission.CAMERA) },
                    )
                    HorizontalDivider(
                        color = MaterialTheme.colorScheme.outlineVariant,
                        modifier = Modifier.padding(vertical = 8.dp),
                    )
                    Text(
                        stringResource(R.string.settings_battery),
                        style = MaterialTheme.typography.titleSmall,
                    )
                    Text(
                        stringResource(R.string.settings_battery_body),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    TextButton(onClick = {
                        runCatching {
                            context.startActivity(
                                Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
                                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                            )
                        }
                    }) {
                        val power = context.getSystemService(PowerManager::class.java)
                        Text(
                            if (power.isIgnoringBatteryOptimizations(context.packageName)) {
                                "Batería sin restricciones · abrir ajustes"
                            } else {
                                "Abrir ajustes de batería"
                            },
                        )
                    }
                }
            }

            // --- Updates ----------------------------------------------------
            section(R.string.settings_updates)
            item {
                SettingsBlock {
                    if (!updater.isSupported()) {
                        Text(
                            "El canal Play no usa el actualizador GitHub.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else {
                        SettingSwitch(
                            title = stringResource(R.string.settings_auto_updates),
                            checked = settings.autoCheckUpdates,
                            onCheckedChange = { value ->
                                scope.launch {
                                    repository.updateSettings {
                                        it.put("autoCheckUpdates", value)
                                    }
                                }
                            },
                        )
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            TextButton(onClick = ::checkUpdate, enabled = !checkingUpdate) {
                                if (checkingUpdate) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(16.dp),
                                        strokeWidth = 2.dp,
                                    )
                                    Spacer(Modifier.width(6.dp))
                                }
                                Text(stringResource(R.string.settings_check_updates))
                            }
                        }
                        updateInfo?.let { info ->
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            Spacer(Modifier.height(8.dp))
                            Text(
                                "v${info.version}",
                                style = MaterialTheme.typography.titleMedium,
                            )
                            if (info.notes.isNotBlank()) {
                                Text(
                                    info.notes,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 6,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Text(
                                "APK arm64 · ${formatBytes(info.sizeBytes ?: 0L)}",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            if (downloading) {
                                LinearProgressIndicator(
                                    progress = { downloadProgress },
                                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                                )
                            }
                            val apk = downloadedApk
                            if (apk == null) {
                                TextButton(onClick = { downloadUpdate(info) }, enabled = !downloading) {
                                    Text(stringResource(R.string.action_download))
                                }
                            } else {
                                TextButton(onClick = {
                                    if (!updater.canInstall()) {
                                        updater.openInstallPermissionSettings()
                                        repository.notify("Concede el permiso de instalar apps")
                                    } else {
                                        updater.install(apk)
                                            .onFailure {
                                                repository.notify(
                                                    it.message ?: "No se pudo abrir el instalador",
                                                )
                                            }
                                    }
                                }) {
                                    Text(stringResource(R.string.action_install))
                                }
                            }
                        }
                    }
                }
            }

            // --- About ------------------------------------------------------
            section(R.string.settings_about)
            item {
                SettingsBlock {
                    Text(
                        text = stringResource(
                            R.string.settings_version,
                            BuildConfig.VERSION_NAME,
                            coreVersionText,
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Text(
                        text = stringResource(R.string.about_body),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                    TextButton(onClick = {
                        runCatching {
                            context.startActivity(
                                Intent(
                                    Intent.ACTION_VIEW,
                                    Uri.parse("https://github.com/dbqp01/ciacco"),
                                ),
                            )
                        }
                    }) {
                        Text(stringResource(R.string.about_repo))
                    }
                }
            }
        }
        CiaccoTopBar(
            title = stringResource(R.string.nav_settings),
            actions = {
                Box {
                    TextButton(onClick = {
                        focus.clearFocus()
                        sectionsOpen = true
                    }) {
                        Text("Secciones")
                        Icon(Icons.Rounded.ArrowDropDown, contentDescription = null)
                    }
                    DropdownMenu(expanded = sectionsOpen, onDismissRequest = { sectionsOpen = false }) {
                        rows.sections.forEach { (label, index) ->
                            DropdownMenuItem(
                                text = { Text(stringResource(label)) },
                                onClick = {
                                    sectionsOpen = false
                                    scope.launch {
                                        if (reducedMotion) listState.scrollToItem(index)
                                        else listState.animateScrollToItem(index)
                                    }
                                },
                            )
                        }
                    }
                }
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            state = listState,
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, bottom = 32.dp),
        ) {
            items(rows.entries, key = { it.key }) { it.content() }
        }
    }

    if (timeDialog) {
        var text by remember { mutableStateOf(scheduleTime) }
        AlertDialog(
            onDismissRequest = { timeDialog = false },
            title = { Text(stringResource(R.string.settings_sync_time)) },
            text = {
                OutlinedTextField(
                    value = text,
                    onValueChange = { text = it.filter { ch -> ch.isDigit() || ch == ':' }.take(5) },
                    label = { Text("HH:mm") },
                    singleLine = true,
                    shape = RoundedCornerShape(6.dp),
                    keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(
                        keyboardType = KeyboardType.Number,
                    ),
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    val match = Regex("^([01]?\\d|2[0-3]):([0-5]\\d)$").matchEntire(text.trim())
                    if (match != null) {
                        val hour = match.groupValues[1].toInt()
                        val minute = match.groupValues[2].toInt()
                        scheduleTime = String.format(Locale.ROOT, "%02d:%02d", hour, minute)
                        SyncScheduler(context).update(scheduleEnabled, hour, minute)
                        timeDialog = false
                    } else {
                        repository.notify("Hora no válida, usa HH:mm")
                    }
                }) {
                    Text(stringResource(R.string.action_save))
                }
            },
            dismissButton = {
                TextButton(onClick = { timeDialog = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }
    if (forgetting) {
        AlertDialog(
            onDismissRequest = { forgetting = false },
            title = { Text(stringResource(R.string.action_forget_pairing)) },
            text = { Text("Se borrará el token del PC. Los archivos sincronizados se quedan en el teléfono.") },
            confirmButton = {
                TextButton(onClick = {
                    forgetting = false
                    scope.launch {
                        repository.forgetPairing()
                            .onSuccess { repository.notify("Emparejamiento olvidado") }
                            .onFailure {
                                repository.notify(it.message ?: "No se pudo olvidar")
                            }
                    }
                }) {
                    Text(stringResource(R.string.action_forget_pairing))
                }
            },
            dismissButton = {
                TextButton(onClick = { forgetting = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }

    configTarget?.let { targetPlugin ->
        PluginConfigDialog(
            plugin = targetPlugin,
            onDismiss = { configTarget = null },
            onSave = { patchJson ->
                scope.launch {
                    repository.setPluginConfig(targetPlugin.id, targetPlugin.enabled, patchJson)
                        .onSuccess {
                            configTarget = null
                            repository.notify("Configuración guardada")
                        }
                        .onFailure { repository.notify(it.message ?: "Error al guardar configuración") }
                }
            },
            onError = repository::notify,
        )
    }
}

@Composable
private fun PluginConfigDialog(
    plugin: PluginInfoUi,
    onDismiss: () -> Unit,
    onSave: (JSONObject) -> Unit,
    onError: (String) -> Unit,
) {
    val drafts = remember(plugin.id, plugin.config) {
        plugin.configSchema.associate { field ->
            val raw = plugin.config.opt(field.key)
            val initial = when {
                field.secret -> ""
                raw == null || raw == JSONObject.NULL -> ""
                raw is String -> raw
                else -> raw.toString()
            }
            field.key to initial
        }.toMutableMap()
    }
    var revision by remember(plugin.id) { mutableStateOf(0) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Configurar ${plugin.name}") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                plugin.configSchema.forEach { field ->
                    val currentValue = remember(revision, field.key) { drafts[field.key].orEmpty() }
                    val isStoredSecret = field.secret && plugin.config.optString(field.key) == "********"
                    OutlinedTextField(
                        value = currentValue,
                        onValueChange = { next ->
                            drafts[field.key] = next
                            revision++
                        },
                        label = { Text(field.label + if (field.required) " *" else "") },
                        placeholder = if (isStoredSecret) {
                            { Text("Guardado (dejar vacío para mantener)") }
                        } else null,
                        singleLine = field.type != "json",
                        visualTransformation = if (field.secret) {
                            PasswordVisualTransformation()
                        } else {
                            VisualTransformation.None
                        },
                        shape = RoundedCornerShape(6.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        },
        confirmButton = {
            TextButton(onClick = {
                val patch = JSONObject()
                for (field in plugin.configSchema) {
                    val value = drafts[field.key].orEmpty()
                    if (field.secret && value.isEmpty()) {
                        continue
                    }
                    if (field.type == "json") {
                        val trimmed = value.trim()
                        if (trimmed.isEmpty()) {
                            patch.put(field.key, JSONObject.NULL)
                        } else {
                            val parsed = runCatching { org.json.JSONTokener(trimmed).nextValue() }.getOrElse {
                                onError("JSON inválido en ${field.label}")
                                return@TextButton
                            }
                            patch.put(field.key, parsed)
                        }
                    } else {
                        patch.put(field.key, value)
                    }
                }
                onSave(patch)
            }) {
                Text(stringResource(R.string.action_save))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(stringResource(R.string.action_cancel))
            }
        },
    )
}

/** Build the jump index with the lazy rows. Active jobs and pairing can add/remove rows at runtime. */
private class SettingsRows {
    class Entry(val key: String, val content: @Composable () -> Unit)

    val entries = mutableListOf<Entry>()
    val sections = linkedMapOf<Int, Int>()
    private var current = 0

    fun section(labelId: Int) {
        current = labelId
        sections[labelId] = entries.size
        item { SettingsSection(stringResource(labelId)) }
    }

    fun item(content: @Composable () -> Unit) {
        val withinSection = entries.size - sections.getValue(current)
        entries += Entry("$current:$withinSection", content)
    }
}

@Composable
private fun AccentPalette(value: String, onSelect: (String) -> Unit) {
    FlowRow(
        modifier = Modifier.fillMaxWidth().selectableGroup(),
        maxItemsInEachRow = 4,
        horizontalArrangement = Arrangement.SpaceEvenly,
    ) {
        CiaccoAccents.choices.forEach { hex ->
            val selected = value.equals(hex, ignoreCase = true)
            val color = parseAccent(hex) ?: MaterialTheme.colorScheme.primary
            val name = when (hex) {
                "#ededed" -> "Neutro"
                "#f43f5e" -> "Coral"
                "#f59e0b" -> "Ámbar"
                "#10b981" -> "Esmeralda"
                "#3b82f6" -> "Azul"
                "#8b5cf6" -> "Violeta"
                "#ec4899" -> "Rosa"
                "#14b8a6" -> "Turquesa"
                else -> hex
            }
            Box(
                modifier = Modifier.size(48.dp).clip(MaterialTheme.shapes.large)
                    .selectable(selected = selected, role = Role.RadioButton, onClick = { onSelect(hex) })
                    .semantics { contentDescription = name },
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    modifier = Modifier.size(34.dp)
                        .background(color, MaterialTheme.shapes.medium)
                        .border(
                            width = if (selected) 2.dp else 1.dp,
                            color = if (selected) MaterialTheme.colorScheme.onSurface
                            else MaterialTheme.colorScheme.outlineVariant,
                            shape = MaterialTheme.shapes.medium,
                        ),
                    contentAlignment = Alignment.Center,
                ) {
                    if (selected) {
                        Icon(Icons.Rounded.Check, contentDescription = null, tint = onColorFor(color))
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsSection(title: String) {
    Spacer(Modifier.height(22.dp))
    Text(
        text = title,
        style = MaterialTheme.typography.headlineSmall,
        modifier = Modifier.padding(bottom = 6.dp).semantics { heading() },
    )
    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
}

@Composable
private fun SettingsBlock(content: @Composable () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 10.dp)
            .background(MaterialTheme.colorScheme.surfaceContainer, MaterialTheme.shapes.large)
            .padding(horizontal = 14.dp, vertical = 12.dp),
    ) {
        content()
    }
}

@Composable
private fun SettingSwitch(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    subtitle: String? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .toggleable(value = checked, role = Role.Switch, onValueChange = onCheckedChange)
            .padding(vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f).padding(end = 12.dp)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            if (subtitle != null) {
                Text(
                    subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        Switch(checked = checked, onCheckedChange = null)
    }
}

@Composable
private fun ChoiceBox(label: String, selected: Boolean, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .heightIn(min = 48.dp)
            .clip(MaterialTheme.shapes.medium)
            .background(
                if (selected) MaterialTheme.colorScheme.primary
                else MaterialTheme.colorScheme.surfaceContainerHigh,
            )
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            color = if (selected) MaterialTheme.colorScheme.onPrimary
            else MaterialTheme.colorScheme.onSurface,
        )
    }
}

@Composable
private fun PermissionRow(title: String, granted: Boolean, onRequest: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (granted) {
            Icon(
                Icons.Rounded.Check,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.primary,
                modifier = Modifier.size(18.dp),
            )
        } else {
            Icon(
                Icons.Rounded.Warning,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.error,
                modifier = Modifier.size(18.dp),
            )
        }
        Spacer(Modifier.width(10.dp))
        Text(title, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
        if (granted) {
            Text(
                "Concedido",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        } else {
            TextButton(onClick = onRequest) {
                Text(stringResource(R.string.permission_grant))
            }
        }
    }
}

@Composable
private fun JobRow(job: JobInfo, onCancel: (String) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                text = "${job.kind} · ${job.state}",
                style = MaterialTheme.typography.bodySmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (job.progress > 0f && job.state !in setOf("done", "failed", "cancelled")) {
                LinearProgressIndicator(
                    progress = { job.progress.coerceIn(0f, 1f) },
                    modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
                )
            }
            if (!job.error.isNullOrBlank()) {
                Text(
                    job.error,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
        if (job.state !in setOf("done", "failed", "cancelled")) {
            TextButton(onClick = { onCancel(job.id) }) {
                Text(stringResource(R.string.action_cancel))
            }
        }
    }
}

@Composable
private fun RemoteControls(remote: RemoteNowPlaying?, onAction: (String) -> Unit) {
    Column {
        if (remote == null) {
            Text(
                stringResource(R.string.sync_remote_idle),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        } else {
            Text(
                text = remote.title ?: stringResource(R.string.no_track),
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = listOfNotNull(remote.artist, remote.device).joinToString(" · "),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = { onAction("previous") }) {
                    Text(stringResource(R.string.action_previous))
                }
                TextButton(onClick = { onAction(if (remote.isPlaying) "pause" else "play") }) {
                    Text(
                        if (remote.isPlaying) stringResource(R.string.action_pause)
                        else stringResource(R.string.action_play),
                    )
                }
                TextButton(onClick = { onAction("next") }) {
                    Text(stringResource(R.string.action_next))
                }
            }
        }
    }
}

private fun formatBytes(bytes: Long): String {
    if (bytes <= 0) return "0 B"
    val units = listOf("B", "KB", "MB", "GB", "TB")
    var value = bytes.toDouble()
    var unit = 0
    while (value >= 1024 && unit < units.lastIndex) {
        value /= 1024
        unit++
    }
    return if (unit == 0) "${value.toLong()} ${units[unit]}"
    else String.format(Locale.ROOT, "%.1f %s", value, units[unit])
}
