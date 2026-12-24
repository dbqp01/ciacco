package io.ciacco.app.ui.screens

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
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.QrCode
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.BuildConfig
import io.ciacco.app.CiaccoApplication
import io.ciacco.app.R
import io.ciacco.app.core.DiscoveredServer
import io.ciacco.app.core.JobInfo
import io.ciacco.app.core.PluginInfoUi
import io.ciacco.app.core.RemoteNowPlaying
import io.ciacco.app.core.SyncState
import io.ciacco.app.core.YtmSidecarStatus
import io.ciacco.app.ffi.coreVersion
import io.ciacco.app.sync.SyncForegroundService
import io.ciacco.app.sync.SyncScheduler
import io.ciacco.app.ui.components.CiaccoBadge
import io.ciacco.app.ui.components.CiaccoDivider
import io.ciacco.app.ui.components.CiaccoFilterChip
import io.ciacco.app.ui.components.CiaccoGhostButton
import io.ciacco.app.ui.components.CiaccoGlassIconButton
import io.ciacco.app.ui.components.CiaccoHeader
import io.ciacco.app.ui.components.CiaccoPrimaryButton
import io.ciacco.app.ui.components.CiaccoTonalButton
import io.ciacco.app.ui.components.GlassCard
import io.ciacco.app.ui.components.LocalLibraryAccess
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.theme.CiaccoAccents
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import io.ciacco.app.ui.theme.onColorFor
import io.ciacco.app.ui.theme.parseHexColor
import io.ciacco.app.update.UpdateInfo
import java.io.File
import java.text.DateFormat
import java.util.Date
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener

// Only the packaged bridge owns this exact catalogue identity; do not hide
// unrelated desktop services or pretend an absent native binary is available.
internal fun isBundledYtm(id: String, available: Boolean): Boolean =
    available && id == "yt-music"

internal fun bundledYtmStatusLabel(
    enabled: Boolean,
    online: Boolean,
    status: YtmSidecarStatus,
): String = when {
    !enabled -> "Desactivado"
    !online -> "En espera de Internet"
    status == YtmSidecarStatus.Ready -> "Activo"
    status == YtmSidecarStatus.Starting -> "Iniciando servicio local..."
    status == YtmSidecarStatus.Unavailable -> "Servicio no disponible"
    else -> "Preparando servicio local..."
}

@Composable
fun SettingsScreen(
    onBack: () -> Unit,
    onOpenQr: () -> Unit,
    onOpenSearch: () -> Unit,
) {
    val repository = LocalRepository.current
    val context = LocalContext.current
    val access = LocalLibraryAccess.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val reducedMotion = CiaccoTheme.reducedMotion
    val scope = rememberCoroutineScope()
    val prefs = repository.prefs
    val updater = remember { (context.applicationContext as CiaccoApplication).container.updater }

    val library by repository.library.collectAsStateWithLifecycle()
    val settings by repository.settings.collectAsStateWithLifecycle()
    val jobs by repository.jobs.collectAsStateWithLifecycle()
    val pairing by repository.pairing.collectAsStateWithLifecycle()
    val syncState by repository.syncState.collectAsStateWithLifecycle()
    val plugins by repository.plugins.collectAsStateWithLifecycle()
    val bundledYtmAvailable = repository.bundledYtmAvailable
    val bundledYtmEnabled by repository.bundledYtmEnabled.collectAsStateWithLifecycle()
    val ytmSidecarStatus by repository.ytmSidecarStatus.collectAsStateWithLifecycle()
    var changingBundledYtm by remember { mutableStateOf(false) }

    fun changeBundledYtm(enabled: Boolean) {
        if (changingBundledYtm) return
        changingBundledYtm = true
        scope.launch {
            try {
                repository.setBundledYtmEnabled(enabled)
                    .onFailure {
                        repository.notify(if (enabled) "No se pudo iniciar YouTube Music" else "No se pudo desactivar YouTube Music")
                    }
            } finally {
                changingBundledYtm = false
            }
        }
    }
    val marketplace by repository.marketplace.collectAsStateWithLifecycle()
    val marketplaceLoading by repository.marketplaceLoading.collectAsStateWithLifecycle()
    val marketplaceError by repository.marketplaceError.collectAsStateWithLifecycle()
    val remoteState by repository.remote.collectAsStateWithLifecycle()

    var coreVersionText by remember { mutableStateOf("…") }
    var bundledCatalog by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var officialCatalog by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var officialCatalogLoading by remember { mutableStateOf(false) }
    var officialCatalogError by remember { mutableStateOf<String?>(null) }

    fun loadOfficialCatalog(mode: String) {
        if (!settings.internetEnabled || !settings.pluginCatalogueOnline || officialCatalogLoading) return
        officialCatalogLoading = true
        officialCatalogError = null
        scope.launch {
            repository.pluginsCatalogue(mode)
                .onSuccess { report ->
                    val arr = report.optJSONArray("entries") ?: JSONArray()
                    officialCatalog = (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
                    val repos = report.optJSONArray("repositories")
                    if (officialCatalog.isEmpty() && repos != null && repos.length() > 0) {
                        val firstIssue = repos.optJSONObject(0)?.optString("issue").orEmpty()
                        if (firstIssue.isNotBlank()) {
                            officialCatalogError = "No se pudo leer el catálogo oficial ($firstIssue)."
                        }
                    }
                }
                .onFailure { err ->
                    officialCatalogError = err.message ?: "No se pudo consultar el catálogo oficial"
                }
            officialCatalogLoading = false
        }
    }

    LaunchedEffect(Unit) {
        coreVersionText = withContext(Dispatchers.IO) {
            runCatching { coreVersion() }.getOrDefault("?")
        }
        repository.bundledPlugins().onSuccess { bundledCatalog = it }
        if (settings.internetEnabled && settings.pluginCatalogueOnline) {
            loadOfficialCatalog("open")
        }
        if (settings.internetEnabled && marketplace.isEmpty() && !marketplaceLoading) {
            repository.fetchMarketplace()
        }
    }

    var notificationsGranted by remember {
        mutableStateOf(NotificationManagerCompat.from(context).areNotificationsEnabled())
    }
    val notificationLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { notificationsGranted = NotificationManagerCompat.from(context).areNotificationsEnabled() }

    var cameraGranted by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }
    val cameraLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { cameraGranted = it }

    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner, context) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                notificationsGranted = NotificationManagerCompat.from(context).areNotificationsEnabled()
                cameraGranted = ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                    PackageManager.PERMISSION_GRANTED
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    fun applyPatch(key: String, value: Any) {
        scope.launch {
            repository.patchSettings(JSONObject().put(key, value))
                .onFailure { repository.notify(it.message ?: "No se pudo guardar el ajuste") }
        }
    }

    fun applySetting(key: String, value: Any) {
        scope.launch {
            repository.updateSettings { it.put(key, value) }
                .onFailure { repository.notify(it.message ?: "No se pudo guardar el ajuste") }
        }
    }

    var registryInput by remember { mutableStateOf("") }
    var pluginUrlInput by remember { mutableStateOf("") }
    var installingPlugin by remember { mutableStateOf(false) }
    var configTarget by remember { mutableStateOf<PluginInfoUi?>(null) }

    var crossfade by remember(settings.crossfadeSeconds) {
        mutableFloatStateOf(settings.crossfadeSeconds.toFloat())
    }
    var fontSp by remember { mutableFloatStateOf(prefs.lyricsFontSp.toFloat()) }
    var highContrast by remember { mutableStateOf(prefs.lyricsHighContrast) }
    var eqSheetOpen by remember { mutableStateOf(false) }

    var scheduleEnabled by remember { mutableStateOf(prefs.syncScheduleEnabled) }
    var scheduleTime by remember { mutableStateOf(formatClockTime(prefs.syncHour, prefs.syncMinute)) }
    var timeDialog by remember { mutableStateOf(false) }
    var manualUrl by remember(pairing?.url) { mutableStateOf(pairing?.url.orEmpty()) }
    var manualToken by remember(pairing?.token) { mutableStateOf(pairing?.token.orEmpty()) }
    var pairingBusy by remember { mutableStateOf(false) }
    var forgetting by remember { mutableStateOf(false) }
    var discovering by remember { mutableStateOf(false) }
    var discovered by remember { mutableStateOf<List<DiscoveredServer>>(emptyList()) }
    var mirrorRoot by remember { mutableStateOf<String?>(null) }

    var checkingUpdate by remember { mutableStateOf(false) }
    var updateInfo by remember { mutableStateOf<UpdateInfo?>(null) }
    var downloading by remember { mutableStateOf(false) }
    var downloadProgress by remember { mutableFloatStateOf(0f) }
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

    val listState = rememberLazyListState()
    val rows = SettingsRowsBuilder().apply {
        // --- Apariencia ---
        section("Apariencia")
        item {
            SettingsCard {
                Text(stringResource(R.string.settings_theme), style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                FlowRow(
                    modifier = Modifier.fillMaxWidth().selectableGroup(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    listOf(
                        "dark" to stringResource(R.string.theme_dark),
                        "light" to stringResource(R.string.theme_light),
                        "system" to stringResource(R.string.theme_system),
                    ).forEach { (key, label) ->
                        CiaccoFilterChip(
                            label = label,
                            selected = settings.theme == key,
                            onClick = { applyPatch("theme", key) },
                        )
                    }
                }
                CiaccoDivider()
                Text(stringResource(R.string.settings_accent), style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                AccentSwatchRow(
                    value = settings.accentColor,
                    onSelect = { hex -> applyPatch("accentColor", hex) },
                )
                SettingSwitchRow(
                    title = stringResource(R.string.settings_follow_cover),
                    subtitle = "Usa la paleta OKLCH de la carátula para el bloom y acentos.",
                    checked = settings.followAlbumCoverColor,
                    onCheckedChange = { v -> applySetting("followAlbumCoverColor", v) },
                )
                SettingSwitchRow(
                    title = stringResource(R.string.settings_reduced_motion),
                    checked = settings.reducedMotion,
                    onCheckedChange = { v -> applyPatch("reducedMotion", v) },
                )
            }
        }
        item {
            SettingsCard {
                Text("Bloom atmosférico", style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    listOf(
                        "bokeh" to stringResource(R.string.effects_bokeh),
                        "lava" to stringResource(R.string.effects_lava),
                        "rorschach" to stringResource(R.string.effects_rorschach),
                    ).forEach { (key, label) ->
                        CiaccoFilterChip(
                            label = label,
                            selected = settings.bloomStyle == key,
                            onClick = { applySetting("bloomStyle", key) },
                        )
                    }
                }
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    listOf(
                        "off" to stringResource(R.string.effects_off),
                        "subtle" to stringResource(R.string.effects_subtle),
                        "intense" to stringResource(R.string.effects_intense),
                    ).forEach { (key, label) ->
                        CiaccoFilterChip(
                            label = label,
                            selected = settings.bloomIntensity == key,
                            onClick = { applySetting("bloomIntensity", key) },
                        )
                    }
                }
                SettingSwitchRow(
                    title = stringResource(R.string.settings_lite_mode),
                    subtitle = stringResource(R.string.effects_lite_hint),
                    checked = settings.liteMode,
                    onCheckedChange = { v -> applySetting("liteMode", v) },
                )
            }
        }

        // --- Audio & Reproducción ---
        section("Audio")
        item {
            SettingsCard {
                SettingSwitchRow(
                    title = "Cola infinita",
                    subtitle = "Continúa automáticamente con radio local o de plugins.",
                    checked = settings.infiniteQueue,
                    onCheckedChange = { v ->
                        scope.launch {
                            repository.setInfiniteQueue(v)
                                .onFailure { repository.notify(it.message ?: "No se pudo guardar el ajuste") }
                        }
                    },
                )
                SettingSwitchRow(
                    title = stringResource(R.string.settings_gapless),
                    checked = settings.gaplessPlayback,
                    onCheckedChange = { v -> applyPatch("gaplessPlayback", v) },
                )
                SettingSwitchRow(
                    title = stringResource(R.string.settings_ambient_mode),
                    subtitle = stringResource(R.string.settings_ambient_hint),
                    checked = settings.ambientMode,
                    onCheckedChange = { v -> applyPatch("ambientMode", v) },
                )
                Text(
                    text = "${stringResource(R.string.settings_crossfade)}: ${crossfade.roundToInt()} s",
                    style = MaterialTheme.typography.titleSmall,
                    color = tokens.ink,
                )
                Slider(
                    value = crossfade,
                    onValueChange = { crossfade = it },
                    valueRange = 0f..12f,
                    steps = 11,
                    colors = SliderDefaults.colors(thumbColor = bloom.accent, activeTrackColor = bloom.accent),
                    onValueChangeFinished = { applySetting("crossfadeSeconds", crossfade.roundToInt()) },
                )
                Text(stringResource(R.string.settings_replaygain), style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf("off" to "Off", "track" to "Pista", "album" to "Álbum").forEach { (key, label) ->
                        CiaccoFilterChip(
                            label = label,
                            selected = settings.replayGainMode == key,
                            onClick = { applySetting("replayGainMode", key) },
                        )
                    }
                }
                CiaccoDivider()
                CiaccoTonalButton(
                    label = "Abrir ecualizador (10 bandas)",
                    icon = Icons.Rounded.GraphicEq,
                    onClick = { eqSheetOpen = true },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
        item {
            SettingsCard {
                Text(stringResource(R.string.settings_controls), style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                Text(
                    text = "Elige los controles visibles en Now Playing.",
                    style = CiaccoType.trackMeta,
                    color = tokens.inkSecondary,
                )
                val active = settings.controlsLayout.ifEmpty { DEFAULT_CONTROLS_LAYOUT }
                CONTROL_LAYOUT_LABELS.forEach { (id, label) ->
                    val checked = id in active || id == "play"
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 44.dp)
                            .toggleable(
                                value = checked,
                                enabled = id != "play",
                                role = Role.Checkbox,
                                onValueChange = { next ->
                                    val updated = if (next) (active + id).distinct() else active - id
                                    scope.launch { repository.setControlsLayout(updated) }
                                },
                            ),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Checkbox(checked = checked, onCheckedChange = null, enabled = id != "play")
                        Spacer(Modifier.width(10.dp))
                        Text(label, style = MaterialTheme.typography.bodyMedium, color = tokens.ink)
                    }
                }
            }
        }

        // --- Red & Privacidad ---
        section("Red")
        item {
            SettingsCard {
                SettingSwitchRow(
                    title = "Conexión a internet",
                    subtitle = "Al desactivar, se ocultan filtros remotos y todo queda 100% local.",
                    checked = settings.internetEnabled,
                    onCheckedChange = { v -> scope.launch { repository.setInternetEnabled(v) } },
                )
                SettingSwitchRow(
                    title = "Catálogos de plugins online",
                    checked = settings.pluginCatalogueOnline,
                    onCheckedChange = { v -> applySetting("pluginCatalogueOnline", v) },
                )
            }
        }

        // --- Plugins & Marketplace ---
        section("Plugins")
        if (bundledYtmAvailable) {
            item {
                SettingsCard {
                    Text("YouTube Music", style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                    Text(
                        bundledYtmStatusLabel(bundledYtmEnabled, settings.internetEnabled, ytmSidecarStatus),
                        style = CiaccoType.trackMeta,
                        color = if (bundledYtmEnabled && settings.internetEnabled &&
                            ytmSidecarStatus == YtmSidecarStatus.Unavailable
                        ) tokens.error else tokens.inkSecondary,
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        if (!bundledYtmEnabled) {
                            CiaccoPrimaryButton(
                                label = if (changingBundledYtm) "Activando..." else "Activar",
                                icon = Icons.Rounded.Add,
                                enabled = !changingBundledYtm,
                                loading = changingBundledYtm,
                                onClick = { changeBundledYtm(true) },
                            )
                        } else {
                            if (settings.internetEnabled && ytmSidecarStatus == YtmSidecarStatus.Unavailable) {
                                CiaccoTonalButton(
                                    label = "Reintentar",
                                    enabled = !changingBundledYtm,
                                    onClick = { changeBundledYtm(true) },
                                )
                            }
                            CiaccoTonalButton(
                                label = if (changingBundledYtm) "Espera..." else "Desactivar",
                                enabled = !changingBundledYtm,
                                onClick = { changeBundledYtm(false) },
                            )
                        }
                    }
                }
            }
        }
        item {
            SettingsCard {
                val otherPlugins = plugins.filterNot { isBundledYtm(it.id, bundledYtmAvailable) }
                Text("Plugins instalados", style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                if (otherPlugins.isEmpty()) {
                    Text(
                        text = if (bundledYtmAvailable) "No hay otros plugins instalados." else "Sin plugins instalados todavía.",
                        style = CiaccoType.trackMeta,
                        color = tokens.inkSecondary,
                    )
                } else {
                    otherPlugins.forEach { plugin ->
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(Modifier.weight(1f).padding(end = 8.dp)) {
                                    Text(
                                        text = "${plugin.name} · v${plugin.version}",
                                        style = MaterialTheme.typography.bodyMedium,
                                        fontWeight = FontWeight.Medium,
                                        color = tokens.ink,
                                    )
                                    Text(
                                        text = plugin.capabilities.joinToString(" · ").ifBlank { plugin.runtime },
                                        style = CiaccoType.trackMeta,
                                        color = tokens.inkSecondary,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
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
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                if (plugin.configSchema.isNotEmpty()) {
                                    CiaccoGhostButton(
                                        label = "Configurar",
                                        onClick = { configTarget = plugin },
                                        contentColor = bloom.accent,
                                    )
                                }
                                if (plugin.enabled && "import_likes" in plugin.capabilities) {
                                    CiaccoGhostButton(
                                        label = "Importar Me gusta",
                                        onClick = {
                                            scope.launch {
                                                repository.importPluginLikes(plugin.id)
                                                    .onSuccess { (l, r) -> repository.notify("Me gusta: $l locales, $r remotos") }
                                                    .onFailure { repository.notify(it.message ?: "Error al importar") }
                                            }
                                        },
                                    )
                                }
                                CiaccoGhostButton(
                                    label = "Desinstalar",
                                    contentColor = tokens.error,
                                    onClick = {
                                        scope.launch {
                                            repository.uninstallPlugin(plugin.id)
                                                .onSuccess { repository.notify("Plugin desinstalado") }
                                                .onFailure { repository.notify(it.message ?: "Error al desinstalar") }
                                        }
                                    },
                                )
                            }
                            CiaccoDivider()
                        }
                    }
                }

                val otherBundled = bundledCatalog.filterNot { isBundledYtm(it.optString("id"), bundledYtmAvailable) }
                if (otherBundled.isNotEmpty()) {
                    Text("Incluidos", style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                    otherBundled.forEach { entry ->
                        val id = entry.optString("id")
                        val name = entry.optString("name", id)
                        val installed = plugins.any { it.id == id }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(name, style = MaterialTheme.typography.bodyMedium, color = tokens.ink, modifier = Modifier.weight(1f))
                            CiaccoTonalButton(
                                label = if (installed) "Instalado" else "Activar",
                                enabled = !installed && !installingPlugin,
                                onClick = {
                                    installingPlugin = true
                                    scope.launch {
                                        repository.installBundledPlugin(id)
                                            .onSuccess { repository.notify("Instalado: ${it.name}") }
                                            .onFailure { repository.notify(it.message ?: "No se pudo instalar") }
                                        installingPlugin = false
                                    }
                                },
                            )
                        }
                    }
                }

                Text("Instalar por URL directa", style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = pluginUrlInput,
                        onValueChange = { pluginUrlInput = it },
                        label = { Text(".zip o manifest.json") },
                        singleLine = true,
                        shape = RoundedCornerShape(tokens.radii.md),
                        modifier = Modifier.weight(1f),
                    )
                    CiaccoPrimaryButton(
                        label = "Instalar",
                        enabled = pluginUrlInput.isNotBlank() && !installingPlugin,
                        loading = installingPlugin,
                        onClick = {
                            installingPlugin = true
                            scope.launch {
                                repository.installPlugin(pluginUrlInput.trim())
                                    .onSuccess {
                                        pluginUrlInput = ""
                                        repository.notify("Instalado: ${it.name}")
                                    }
                                    .onFailure { repository.notify(it.message ?: "Error al instalar") }
                                installingPlugin = false
                            }
                        },
                    )
                }

                Text("Catálogos (registry.json)", style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                settings.pluginRegistries.forEach { regUrl ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            regUrl,
                            style = CiaccoType.trackMeta,
                            color = tokens.inkSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        CiaccoGlassIconButton(
                            icon = Icons.Rounded.Delete,
                            contentDescription = "Quitar catálogo",
                            onClick = {
                                scope.launch {
                                    repository.setPluginRegistries(settings.pluginRegistries.filterNot { it == regUrl })
                                }
                            },
                            size = 34.dp,
                            iconSize = 16.dp,
                            showSurface = false,
                            tint = tokens.inkSecondary,
                        )
                    }
                }
                OutlinedTextField(
                    value = registryInput,
                    onValueChange = { registryInput = it },
                    label = { Text("https://ejemplo.org/registry.json") },
                    singleLine = true,
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    CiaccoTonalButton(
                        label = "Añadir",
                        enabled = registryInput.isNotBlank(),
                        onClick = {
                            val clean = registryInput.trim()
                            scope.launch {
                                repository.setPluginRegistries((settings.pluginRegistries + clean).distinct())
                                    .onSuccess { registryInput = "" }
                                    .onFailure { repository.notify(it.message ?: "URL no válida") }
                            }
                        },
                    )
                    CiaccoTonalButton(
                        label = if (marketplaceLoading || officialCatalogLoading) "Actualizando…" else "Refrescar catálogo",
                        icon = Icons.Rounded.Refresh,
                        enabled = !marketplaceLoading && !officialCatalogLoading && settings.internetEnabled,
                        onClick = {
                            loadOfficialCatalog("refresh")
                            scope.launch { repository.fetchMarketplace() }
                        },
                    )
                }

                officialCatalogError?.let { err ->
                    Text(err, style = MaterialTheme.typography.bodySmall, color = tokens.error)
                }
                marketplaceError?.let { err ->
                    Text(err, style = MaterialTheme.typography.bodySmall, color = tokens.error)
                }

                val officialIds = remember(officialCatalog) {
                    officialCatalog.mapNotNull { it.optString("id").takeIf(String::isNotBlank) }.toSet()
                }
                val otherOfficial = officialCatalog.filterNot { isBundledYtm(it.optString("id"), bundledYtmAvailable) }
                if (otherOfficial.isNotEmpty()) {
                    Text(
                        "Catálogo oficial (ciacco-plugin-catalog)",
                        style = MaterialTheme.typography.titleSmall,
                        color = tokens.ink,
                    )
                    otherOfficial.forEach { entry ->
                        val id = entry.optString("id")
                        val name = entry.optString("name", id)
                        val version = entry.optString("version")
                        val description = entry.optString("description")
                        val requiresDesktopService = entry.optJSONObject("service") != null
                        val isInstalled = plugins.any { it.id == id }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(Modifier.weight(1f).padding(end = 8.dp)) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Text(
                                        text = if (version.isNotBlank()) "$name · v$version" else name,
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = tokens.ink,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f, fill = false),
                                    )
                                    if (requiresDesktopService) {
                                        CiaccoBadge(label = "PC")
                                    }
                                }
                                if (description.isNotBlank()) {
                                    Text(
                                        description,
                                        style = CiaccoType.trackMeta,
                                        color = tokens.inkSecondary,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                if (requiresDesktopService) {
                                    Text(
                                        "Requiere servicio local en escritorio (no disponible como binario en móvil).",
                                        style = CiaccoType.trackMeta,
                                        color = tokens.inkMuted,
                                    )
                                }
                            }
                            CiaccoTonalButton(
                                label = if (isInstalled) "Instalado" else "Instalar",
                                enabled = !isInstalled && !installingPlugin && !requiresDesktopService,
                                onClick = {
                                    installingPlugin = true
                                    scope.launch {
                                        repository.installCatalogueEntry(entry.toString())
                                            .onSuccess { repository.notify("Instalado: ${it.name}") }
                                            .onFailure { repository.notify(it.message ?: "Error al instalar") }
                                        installingPlugin = false
                                    }
                                },
                            )
                        }
                    }
                }

                marketplace.filterNot { it.id in officialIds || isBundledYtm(it.id, bundledYtmAvailable) }.forEach { entry ->
                    val isInstalled = plugins.any { it.id == entry.id }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f).padding(end = 8.dp)) {
                            Text("${entry.name} · v${entry.version}", style = MaterialTheme.typography.bodyMedium, color = tokens.ink)
                            if (entry.description.isNotBlank()) {
                                Text(entry.description, style = CiaccoType.trackMeta, color = tokens.inkSecondary, maxLines = 2)
                            }
                        }
                        CiaccoTonalButton(
                            label = if (isInstalled) "Instalado" else "Instalar",
                            enabled = !isInstalled && !installingPlugin,
                            onClick = {
                                installingPlugin = true
                                scope.launch {
                                    repository.installPlugin(entry.downloadUrl, entry.sha256)
                                        .onSuccess { repository.notify("Instalado: ${it.name}") }
                                        .onFailure { repository.notify(it.message ?: "Error al instalar") }
                                    installingPlugin = false
                                }
                            },
                        )
                    }
                }

                if (plugins.any { it.enabled && "search" in it.capabilities }) {
                    CiaccoGhostButton(
                        label = "Explorar fuentes en Buscar",
                        onClick = onOpenSearch,
                        contentColor = bloom.accent,
                    )
                }
            }
        }

        // --- Sync LAN v5 ---
        section("Sync LAN")
        item {
            SettingsCard {
                Text(
                    text = if (pairing == null) stringResource(R.string.sync_not_paired)
                    else stringResource(R.string.sync_pairing_ok, pairing!!.remoteUrl ?: pairing!!.url),
                    style = MaterialTheme.typography.titleSmall,
                    color = tokens.ink,
                )
                if (prefs.lastSyncAt > 0L) {
                    Text(
                        "Última sync: ${DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(prefs.lastSyncAt))}",
                        style = CiaccoType.trackMeta,
                        color = tokens.inkSecondary,
                    )
                }
                when (val s = syncState) {
                    is SyncState.Running -> Text(
                        if (s.total > 0) stringResource(R.string.sync_running, s.current.toInt(), s.total.toInt())
                        else stringResource(R.string.sync_preparing),
                        style = MaterialTheme.typography.bodySmall,
                        color = bloom.accent,
                    )
                    is SyncState.Failed -> Text(s.message, style = MaterialTheme.typography.bodySmall, color = tokens.error)
                    is SyncState.Done -> Text(
                        stringResource(R.string.sync_done, s.result.copied, s.result.skipped, s.result.deleted),
                        style = MaterialTheme.typography.bodySmall,
                        color = tokens.success,
                    )
                    SyncState.Idle -> Unit
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    CiaccoPrimaryButton(
                        label = stringResource(R.string.action_scan_qr),
                        icon = Icons.Rounded.QrCode,
                        onClick = onOpenQr,
                    )
                    if (pairing != null) {
                        CiaccoTonalButton(
                            label = stringResource(R.string.action_sync_now),
                            icon = Icons.Rounded.Sync,
                            onClick = { SyncForegroundService.startSync(context) },
                        )
                        CiaccoGhostButton(
                            label = stringResource(R.string.action_cancel_sync),
                            onClick = repository::cancelSync,
                        )
                        CiaccoGhostButton(
                            label = stringResource(R.string.action_forget_pairing),
                            contentColor = tokens.error,
                            onClick = { forgetting = true },
                        )
                    }
                }
            }
        }
        item {
            SettingsCard {
                Text(stringResource(R.string.settings_sync_manual), style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                OutlinedTextField(
                    value = manualUrl,
                    onValueChange = { manualUrl = it },
                    label = { Text("URL (http://IP:puerto)") },
                    singleLine = true,
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = manualToken,
                    onValueChange = { manualToken = it },
                    label = { Text(stringResource(R.string.settings_sync_token)) },
                    singleLine = true,
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    CiaccoPrimaryButton(
                        label = "Emparejar",
                        enabled = manualUrl.isNotBlank() && !pairingBusy,
                        loading = pairingBusy,
                        onClick = { pairWith(manualUrl, manualToken) },
                    )
                    CiaccoTonalButton(
                        label = if (discovering) "Buscando…" else "Descubrir LAN",
                        icon = Icons.Rounded.Refresh,
                        enabled = !discovering,
                        onClick = {
                            discovering = true
                            scope.launch {
                                repository.discover()
                                    .onSuccess { discovered = it }
                                    .onFailure { repository.notify(it.message ?: "No se encontró el PC") }
                                discovering = false
                            }
                        },
                    )
                }
                discovered.forEach { server ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(server.name, style = MaterialTheme.typography.bodyMedium, color = tokens.ink)
                            Text(server.url, style = CiaccoType.trackMeta, color = tokens.inkSecondary)
                        }
                        CiaccoGhostButton(
                            label = "Emparejar",
                            contentColor = bloom.accent,
                            onClick = { pairWith(server.url, server.token) },
                        )
                    }
                }
                CiaccoDivider()
                SettingSwitchRow(
                    title = stringResource(R.string.settings_sync_schedule_enabled),
                    subtitle = stringResource(R.string.settings_sync_schedule),
                    checked = scheduleEnabled,
                    onCheckedChange = { v ->
                        scheduleEnabled = v
                        SyncScheduler(context).update(v, prefs.syncHour, prefs.syncMinute)
                    },
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { timeDialog = true }
                        .padding(vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(stringResource(R.string.settings_sync_time), style = MaterialTheme.typography.bodyMedium, color = tokens.ink, modifier = Modifier.weight(1f))
                    CiaccoBadge(label = scheduleTime, tint = bloom.accent)
                }
                Text(
                    text = "Espejo: ${mirrorRoot ?: "…"} · Libre: ${formatBytes(context.filesDir.usableSpace)}",
                    style = CiaccoType.trackMeta,
                    color = tokens.inkSecondary,
                )
            }
        }
        if (pairing != null) {
            item {
                SettingsCard {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(stringResource(R.string.settings_sync_remote), style = MaterialTheme.typography.titleSmall, color = tokens.ink, modifier = Modifier.weight(1f))
                        CiaccoGlassIconButton(
                            icon = Icons.Rounded.Refresh,
                            contentDescription = stringResource(R.string.action_refresh),
                            onClick = { scope.launch { repository.remoteNowPlaying() } },
                            size = 36.dp,
                            iconSize = 18.dp,
                            showSurface = false,
                        )
                    }
                    RemotePcCard(remote = remoteState, onAction = { repository.remoteControl(it) })
                }
            }
        }

        // --- Letras ---
        section("Letras")
        item {
            SettingsCard {
                SettingSwitchRow(
                    title = stringResource(R.string.settings_download_lyrics),
                    checked = settings.downloadLyricsOnline,
                    onCheckedChange = { v -> applySetting("downloadLyricsOnline", v) },
                )
                SettingSwitchRow(
                    title = stringResource(R.string.settings_save_lrc),
                    checked = settings.saveLyricsToLrc,
                    onCheckedChange = { v -> applySetting("saveLyricsToLrc", v) },
                )
                SettingSwitchRow(
                    title = stringResource(R.string.settings_karaoke),
                    checked = settings.karaokeHeuristic,
                    onCheckedChange = { v -> applySetting("karaokeHeuristic", v) },
                )
                Text("Tamaño de letra: ${fontSp.roundToInt()} sp", style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                Slider(
                    value = fontSp,
                    onValueChange = { fontSp = it },
                    valueRange = 16f..40f,
                    steps = 23,
                    colors = SliderDefaults.colors(thumbColor = bloom.accent, activeTrackColor = bloom.accent),
                    onValueChangeFinished = { prefs.lyricsFontSp = fontSp.roundToInt() },
                )
                SettingSwitchRow(
                    title = "Alto contraste AA en letras",
                    checked = highContrast,
                    onCheckedChange = {
                        highContrast = it
                        prefs.lyricsHighContrast = it
                    },
                )
            }
        }

        // --- Biblioteca ---
        section("Biblioteca")
        item {
            SettingsCard {
                Text(
                    text = pluralTracks(library.tracks.size) +
                        " · ${pluralAlbums(library.albums.size)} · ${pluralArtists(library.artists.size)}",
                    style = CiaccoType.trackMeta,
                    color = tokens.inkSecondary,
                )
                library.folders.forEach { folder ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Rounded.Folder, contentDescription = null, tint = bloom.accent, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(10.dp))
                        Text(folder.path, style = MaterialTheme.typography.bodyMedium, color = tokens.ink, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        CiaccoGlassIconButton(
                            icon = Icons.Rounded.Delete,
                            contentDescription = stringResource(R.string.action_remove),
                            onClick = { scope.launch { repository.removeFolder(folder.id) } },
                            size = 34.dp,
                            iconSize = 16.dp,
                            showSurface = false,
                            tint = tokens.inkSecondary,
                        )
                    }
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    CiaccoTonalButton(
                        label = stringResource(R.string.action_add_music_folder),
                        icon = Icons.Rounded.Add,
                        onClick = access.requestAndScan,
                    )
                    CiaccoTonalButton(
                        label = stringResource(R.string.action_scan_library),
                        icon = Icons.Rounded.Refresh,
                        onClick = {
                            scope.launch {
                                repository.scanLibrary()
                                    .onSuccess { repository.notify("Escaneadas: ${pluralTracks(it)}") }
                                    .onFailure { repository.notify(it.message ?: "Error al escanear") }
                            }
                        },
                    )
                    CiaccoGhostButton(
                        label = stringResource(R.string.action_analyze_library),
                        onClick = {
                            scope.launch {
                                repository.analyzeLibrary(force = true)
                                    .onSuccess { repository.notify("Análisis DSP iniciado") }
                                    .onFailure { repository.notify(it.message ?: "Error al analizar") }
                            }
                        },
                    )
                }
            }
        }
        if (jobs.isNotEmpty()) {
            item {
                SettingsCard {
                    Text(stringResource(R.string.settings_analysis), style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                    jobs.take(6).forEach { job -> JobRow(job, repository::cancelJob) }
                }
            }
        }

        // --- Permisos ---
        section("Permisos")
        item {
            SettingsCard {
                PermissionRow(stringResource(R.string.settings_media_permission), access.granted, access.requestAndScan)
                PermissionRow(
                    title = "${stringResource(R.string.settings_notification_permission)} (controles y Dynamic Island)",
                    granted = notificationsGranted,
                ) {
                    if (Build.VERSION.SDK_INT >= 33) {
                        notificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                    } else {
                        runCatching {
                            context.startActivity(
                                Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                                    .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
                                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                            )
                        }
                    }
                }
                PermissionRow(stringResource(R.string.settings_camera_permission), cameraGranted) {
                    cameraLauncher.launch(Manifest.permission.CAMERA)
                }
                CiaccoDivider()
                val power = context.getSystemService(PowerManager::class.java)
                val unrestricted = power.isIgnoringBatteryOptimizations(context.packageName)
                CiaccoGhostButton(
                    label = if (unrestricted) "Batería sin restricciones · abrir" else "Abrir optimización de batería",
                    onClick = {
                        runCatching {
                            context.startActivity(
                                Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
                                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                            )
                        }
                    },
                )
            }
        }

        // --- Sistema / Actualizaciones / Acerca de ---
        section("Sistema")
        item {
            SettingsCard {
                Text(stringResource(R.string.settings_updates), style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                if (!updater.isSupported()) {
                    Text("Canal Play: las actualizaciones llegan por la tienda.", style = CiaccoType.trackMeta, color = tokens.inkSecondary)
                } else {
                    SettingSwitchRow(
                        title = stringResource(R.string.settings_auto_updates),
                        checked = settings.autoCheckUpdates,
                        onCheckedChange = { v -> applySetting("autoCheckUpdates", v) },
                    )
                    CiaccoTonalButton(
                        label = if (checkingUpdate) "Buscando…" else stringResource(R.string.settings_check_updates),
                        enabled = !checkingUpdate,
                        onClick = {
                            checkingUpdate = true
                            updateInfo = null
                            downloadedApk = null
                            scope.launch {
                                updater.check()
                                    .onSuccess {
                                        updateInfo = it
                                        if (it == null) repository.notify("Ya tienes la última versión")
                                    }
                                    .onFailure { repository.notify(it.message ?: "No se pudo comprobar") }
                                checkingUpdate = false
                            }
                        },
                    )
                    updateInfo?.let { info ->
                        CiaccoDivider()
                        Text("v${info.version} · ${formatBytes(info.sizeBytes ?: 0L)}", style = MaterialTheme.typography.titleSmall, color = tokens.ink)
                        if (info.notes.isNotBlank()) {
                            Text(info.notes, style = CiaccoType.trackMeta, color = tokens.inkSecondary, maxLines = 5, overflow = TextOverflow.Ellipsis)
                        }
                        if (downloading) {
                            LinearProgressIndicator(progress = { downloadProgress }, modifier = Modifier.fillMaxWidth())
                        }
                        val apk = downloadedApk
                        if (apk == null) {
                            CiaccoPrimaryButton(
                                label = stringResource(R.string.action_download),
                                enabled = !downloading,
                                onClick = {
                                    downloading = true
                                    downloadProgress = 0f
                                    scope.launch {
                                        updater.download(info) { d, t ->
                                            if (t > 0) downloadProgress = (d.toFloat() / t).coerceIn(0f, 1f)
                                        }.onSuccess {
                                            downloadedApk = it
                                            repository.notify("APK descargado")
                                        }.onFailure { repository.notify(it.message ?: "Error al descargar") }
                                        downloading = false
                                    }
                                },
                            )
                        } else {
                            CiaccoPrimaryButton(
                                label = stringResource(R.string.action_install),
                                onClick = {
                                    if (!updater.canInstall()) {
                                        updater.openInstallPermissionSettings()
                                        repository.notify("Concede permiso para instalar apps")
                                    } else {
                                        updater.install(apk).onFailure { repository.notify(it.message ?: "Error al abrir instalador") }
                                    }
                                },
                            )
                        }
                    }
                }
                CiaccoDivider()
                CiaccoTonalButton(
                    label = "Ver bienvenida (Onboarding)",
                    onClick = { applySetting("onboardingVersion", 0) },
                    modifier = Modifier.fillMaxWidth(),
                )
                CiaccoDivider()
                Text(
                    text = stringResource(R.string.settings_version, BuildConfig.VERSION_NAME, coreVersionText),
                    style = MaterialTheme.typography.titleSmall,
                    color = tokens.ink,
                )
                Text(stringResource(R.string.about_body), style = CiaccoType.trackMeta, color = tokens.inkSecondary)
                CiaccoGhostButton(
                    label = stringResource(R.string.about_repo),
                    contentColor = bloom.accent,
                    onClick = {
                        runCatching {
                            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/dbqp01/ciacco")))
                        }
                    },
                )
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bg)
            .navigationBarsPadding(),
    ) {
        CiaccoHeader(title = stringResource(R.string.nav_settings), onBack = onBack)

        // Quick jump pills
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            rows.sectionIndices.forEach { (label, index) ->
                CiaccoFilterChip(
                    label = label,
                    selected = false,
                    onClick = {
                        scope.launch {
                            if (reducedMotion) listState.scrollToItem(index)
                            else listState.animateScrollToItem(index)
                        }
                    },
                )
            }
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            state = listState,
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 6.dp, bottom = 56.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            items(
                items = rows.entries,
                key = { it.key },
                contentType = { it.contentType },
            ) { it.content() }
        }
    }

    if (eqSheetOpen) EqualizerSheet(onDismiss = { eqSheetOpen = false })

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
                    shape = RoundedCornerShape(tokens.radii.md),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val parsed = parseClockTime(text)
                        if (parsed != null) {
                            scheduleTime = formatClockTime(parsed.first, parsed.second)
                            SyncScheduler(context).update(scheduleEnabled, parsed.first, parsed.second)
                            timeDialog = false
                        } else {
                            repository.notify("Hora no válida, usa HH:mm")
                        }
                    },
                ) { Text(stringResource(R.string.action_save)) }
            },
            dismissButton = {
                TextButton(onClick = { timeDialog = false }) { Text(stringResource(R.string.action_cancel)) }
            },
        )
    }

    if (forgetting) {
        AlertDialog(
            onDismissRequest = { forgetting = false },
            title = { Text(stringResource(R.string.action_forget_pairing)) },
            text = { Text("Se borrará el token del PC. Tus archivos sincronizados permanecen en el teléfono.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        forgetting = false
                        scope.launch {
                            repository.forgetPairing()
                                .onSuccess { repository.notify("Emparejamiento olvidado") }
                                .onFailure { repository.notify(it.message ?: "Error al olvidar") }
                        }
                    },
                ) { Text(stringResource(R.string.action_forget_pairing), color = tokens.error) }
            },
            dismissButton = {
                TextButton(onClick = { forgetting = false }) { Text(stringResource(R.string.action_cancel)) }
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
                        .onFailure { repository.notify(it.message ?: "Error al guardar") }
                }
            },
            onError = repository::notify,
        )
    }
}

private class SettingsRowsBuilder {
    class Entry(
        val key: String,
        val contentType: String,
        val content: @Composable () -> Unit,
    )

    val entries = mutableListOf<Entry>()
    val sectionIndices = linkedMapOf<String, Int>()
    private var current = ""

    fun section(label: String) {
        current = label
        sectionIndices[label] = entries.size
        entries += Entry("$current:header:${entries.size}", "settings_header") {
            Text(
                text = label.uppercase(),
                style = CiaccoType.eyebrow,
                color = CiaccoTheme.bloom.accent,
                modifier = Modifier
                    .padding(top = 14.dp, bottom = 2.dp, start = 4.dp)
                    .semantics { heading() },
            )
        }
    }

    fun item(content: @Composable () -> Unit) {
        entries += Entry("$current:${entries.size}", "settings_card", content)
    }
}

@Composable
private fun SettingsCard(content: @Composable ColumnScope.() -> Unit) {
    val tokens = CiaccoTheme.tokens
    val surfaceWash = if (tokens.dark) {
        androidx.compose.ui.graphics.Color.White.copy(alpha = 0.05f)
    } else {
        androidx.compose.ui.graphics.Color.Black.copy(alpha = 0.035f)
    }
    GlassCard(
        modifier = Modifier.fillMaxWidth(),
        containerColor = surfaceWash,
        borderColor = androidx.compose.ui.graphics.Color.Transparent,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            content = content,
        )
    }
}

@Composable
private fun SettingSwitchRow(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    subtitle: String? = null,
) {
    val tokens = CiaccoTheme.tokens
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .toggleable(value = checked, role = Role.Switch, onValueChange = onCheckedChange)
            .padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(
            modifier = Modifier.weight(1f).padding(end = 14.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(title, style = MaterialTheme.typography.bodyLarge, color = tokens.ink)
            if (subtitle != null) {
                Text(subtitle, style = CiaccoType.trackMeta, color = tokens.inkSecondary)
            }
        }
        Switch(checked = checked, onCheckedChange = null)
    }
}

@Composable
private fun AccentSwatchRow(value: String, onSelect: (String) -> Unit) {
    val tokens = CiaccoTheme.tokens
    Column(
        modifier = Modifier.fillMaxWidth().selectableGroup(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        CiaccoAccents.choices.chunked(4).forEach { rowChoices ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                rowChoices.forEach { hex ->
                    val selected = value.equals(hex, ignoreCase = true)
                    val color = parseHexColor(hex) ?: tokens.ink
                    Box(
                        modifier = Modifier
                            .size(42.dp)
                            .clip(CircleShape)
                            .background(color)
                            .border(
                                width = if (selected) 2.5.dp else 1.dp,
                                color = if (selected) tokens.ink else tokens.glassStroke,
                                shape = CircleShape,
                            )
                            .selectable(selected = selected, role = Role.RadioButton, onClick = { onSelect(hex) })
                            .semantics { contentDescription = hex },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (selected) {
                            Icon(Icons.Rounded.Check, contentDescription = null, tint = onColorFor(color), modifier = Modifier.size(18.dp))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PermissionRow(title: String, granted: Boolean, onRequest: () -> Unit) {
    val tokens = CiaccoTheme.tokens
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = if (granted) Icons.Rounded.Check else Icons.Rounded.Warning,
            contentDescription = null,
            tint = if (granted) tokens.success else tokens.warning,
            modifier = Modifier.size(18.dp),
        )
        Spacer(Modifier.width(10.dp))
        Text(title, style = MaterialTheme.typography.bodyMedium, color = tokens.ink, modifier = Modifier.weight(1f))
        if (granted) {
            CiaccoBadge(label = "Activo", tint = tokens.success)
        } else {
            CiaccoGhostButton(
                label = stringResource(R.string.permission_grant),
                contentColor = CiaccoTheme.bloom.accent,
                onClick = onRequest,
            )
        }
    }
}

@Composable
private fun JobRow(job: JobInfo, onCancel: (String) -> Unit) {
    val tokens = CiaccoTheme.tokens
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text("${job.kind} · ${job.state}", style = MaterialTheme.typography.bodySmall, color = tokens.ink)
            if (job.progress > 0f && job.state !in setOf("done", "failed", "cancelled")) {
                LinearProgressIndicator(progress = { job.progress.coerceIn(0f, 1f) }, modifier = Modifier.fillMaxWidth())
            }
            if (!job.error.isNullOrBlank()) {
                Text(job.error, style = MaterialTheme.typography.labelSmall, color = tokens.error)
            }
        }
        if (job.state !in setOf("done", "failed", "cancelled")) {
            CiaccoGhostButton(label = stringResource(R.string.action_cancel), onClick = { onCancel(job.id) })
        }
    }
}

@Composable
private fun RemotePcCard(remote: RemoteNowPlaying?, onAction: (String) -> Unit) {
    val tokens = CiaccoTheme.tokens
    if (remote == null) {
        Text(stringResource(R.string.sync_remote_idle), style = CiaccoType.trackMeta, color = tokens.inkSecondary)
    } else {
        Text(remote.title ?: stringResource(R.string.no_track), style = MaterialTheme.typography.titleSmall, color = tokens.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(listOfNotNull(remote.artist, remote.device).joinToString(" · "), style = CiaccoType.trackMeta, color = tokens.inkSecondary)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            CiaccoTonalButton(label = "Ant", onClick = { onAction("previous") })
            CiaccoPrimaryButton(label = if (remote.isPlaying) "Pausa" else "Play", onClick = { onAction(if (remote.isPlaying) "pause" else "play") })
            CiaccoTonalButton(label = "Sig", onClick = { onAction("next") })
        }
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
    var revision by remember(plugin.id) { mutableIntStateOf(0) }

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
                        visualTransformation = if (field.secret) PasswordVisualTransformation() else VisualTransformation.None,
                        shape = RoundedCornerShape(CiaccoTheme.tokens.radii.md),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        },
        confirmButton = {
            TextButton(
                onClick = {
                    val patch = JSONObject()
                    for (field in plugin.configSchema) {
                        val value = drafts[field.key].orEmpty()
                        if (field.secret && value.isEmpty()) continue
                        if (field.type == "json") {
                            val trimmed = value.trim()
                            if (trimmed.isEmpty()) {
                                patch.put(field.key, JSONObject.NULL)
                            } else {
                                val parsed = runCatching { JSONTokener(trimmed).nextValue() }.getOrElse {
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
                },
            ) { Text(stringResource(R.string.action_save)) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}
