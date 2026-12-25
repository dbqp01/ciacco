package io.ciacco.app.ui

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Environment
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.ui.unit.IntOffset
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.LibraryMusic
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.AppContainer
import io.ciacco.app.R
import io.ciacco.app.core.BootState
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.core.Track
import io.ciacco.app.ui.components.CiaccoBrandMark
import io.ciacco.app.ui.components.LibraryAccess
import io.ciacco.app.ui.components.ProvideAppLocals
import io.ciacco.app.ui.player.MiniPlayerBar
import io.ciacco.app.ui.player.NowPlayingSheet
import io.ciacco.app.ui.screens.AddToPlaylistSheet
import io.ciacco.app.ui.screens.AlbumDetailScreen
import io.ciacco.app.ui.screens.RemoteAlbumDetailScreen
import io.ciacco.app.ui.screens.ArtistDetailScreen
import io.ciacco.app.ui.screens.CustomPlaylistScreen
import io.ciacco.app.ui.screens.EqualizerSheet
import io.ciacco.app.ui.screens.GenreDetailScreen
import io.ciacco.app.ui.screens.HomeScreen
import io.ciacco.app.ui.screens.LibraryScreen
import io.ciacco.app.ui.screens.LyricsScreen
import io.ciacco.app.ui.screens.LyricsStudioScreen
import io.ciacco.app.ui.screens.M3uPlaylistScreen
import io.ciacco.app.ui.screens.OnboardingScreen
import io.ciacco.app.ui.screens.QrScannerScreen
import io.ciacco.app.ui.screens.QueueSheet
import io.ciacco.app.ui.screens.SearchScreen
import io.ciacco.app.ui.screens.SettingsScreen
import io.ciacco.app.ui.screens.SleepTimerSheet
import io.ciacco.app.ui.theme.CiaccoMotion
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.pressScale
import java.util.Base64
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

const val ROUTE_HOME = "home"
const val ROUTE_LIBRARY = "library"
const val ROUTE_SEARCH = "search"
const val ROUTE_SETTINGS = "settings"
const val ROUTE_LYRICS = "lyrics"
const val ROUTE_LYRICS_STUDIO = "lyrics-studio"
const val ROUTE_QR = "qr"
private const val ROUTE_ALBUM = "album:"
private const val ROUTE_REMOTE_ALBUM = "remote-album:"
private const val ROUTE_ARTIST = "artist:"
private const val ROUTE_REMOTE_ARTIST = "remote-artist:"
private const val ROUTE_GENRE = "genre:"
private const val ROUTE_CUSTOM_PLAYLIST = "custom:"
private const val ROUTE_M3U_PLAYLIST = "m3u:"
private const val ONBOARDING_VERSION = 1

private fun encodeArg(value: String): String =
    Base64.getUrlEncoder().withoutPadding().encodeToString(value.toByteArray())

private fun decodeArg(value: String): String =
    String(Base64.getUrlDecoder().decode(value))

fun albumRoute(key: String) = ROUTE_ALBUM + encodeArg(key)
private fun remoteAlbumRoute(pluginId: String, remoteId: String) =
    ROUTE_REMOTE_ALBUM + encodeArg(pluginId) + ":" + encodeArg(remoteId)
fun artistRoute(name: String) = ROUTE_ARTIST + encodeArg(name)
private fun remoteArtistRoute(providerId: String, remoteId: String, name: String) =
    ROUTE_REMOTE_ARTIST + encodeArg(providerId) + ":" + encodeArg(remoteId) + ":" + encodeArg(name)
fun genreRoute(name: String) = ROUTE_GENRE + encodeArg(name)
fun customPlaylistRoute(id: String) = ROUTE_CUSTOM_PLAYLIST + encodeArg(id)
fun m3uPlaylistRoute(path: String) = ROUTE_M3U_PLAYLIST + encodeArg(path)

/** Root entry point called by [io.ciacco.app.MainActivity]. */
@Composable
fun CiaccoRoot(container: AppContainer) {
    val repository = container.repository
    val context = LocalContext.current
    val settings by repository.settings.collectAsStateWithLifecycle()
    val coverPalette by repository.coverPalette.collectAsStateWithLifecycle()

    CiaccoTheme(settings = settings, coverPalette = coverPalette) {
        val tokens = CiaccoTheme.tokens
        val boot by repository.boot.collectAsStateWithLifecycle()
        val snackbar = remember { SnackbarHostState() }
        var completedOnboarding by rememberSaveable { mutableStateOf(false) }
        var playlistTracks by remember { mutableStateOf<List<Track>?>(null) }
        val scope = rememberCoroutineScope()

        val mediaAccess = rememberMediaAccess()
        val addMusic = {
            scope.launch {
                val path = Environment
                    .getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC)
                    .absolutePath
                if (repository.library.value.folders.none { it.path == path }) {
                    repository.addFolder(path)
                        .onFailure { repository.notify(it.message ?: "No se pudo añadir /Music") }
                }
                repository.scanLibrary()
                    .onSuccess { repository.notify("Biblioteca escaneada: $it pistas") }
                    .onFailure { repository.notify(it.message ?: "No se pudo escanear la biblioteca") }
            }
            Unit
        }
        val permissionLauncher = rememberLauncherForActivityResult(
            ActivityResultContracts.RequestMultiplePermissions(),
        ) {
            mediaAccess.refresh()
            if (mediaAccess.granted) addMusic()
        }
        val requestAndScan = {
            if (mediaAccess.granted) {
                addMusic()
            } else {
                permissionLauncher.launch(mediaPermissions())
            }
        }

        LaunchedEffect(repository) {
            repository.messages.collect { message ->
                snackbar.showSnackbar(message, withDismissAction = true)
            }
        }

        // Re-open Onboarding reactively whenever Settings resets onboardingVersion below current.
        var prevOnboardingVersion by remember { mutableStateOf(settings.onboardingVersion) }
        LaunchedEffect(settings.onboardingVersion) {
            if (prevOnboardingVersion >= ONBOARDING_VERSION && settings.onboardingVersion < ONBOARDING_VERSION) {
                completedOnboarding = false
            }
            prevOnboardingVersion = settings.onboardingVersion
        }

        LaunchedEffect(boot) {
            if (boot !is BootState.Ready) return@LaunchedEffect
            val prefs = repository.prefs
            if (!repository.settings.value.autoCheckUpdates || !container.updater.isSupported()) {
                return@LaunchedEffect
            }
            val now = System.currentTimeMillis()
            if (now - prefs.lastUpdateCheckAt < 24 * 60 * 60 * 1000L) return@LaunchedEffect
            prefs.lastUpdateCheckAt = now
            container.updater.check().onSuccess { info ->
                if (info != null) {
                    repository.notify(context.getString(R.string.update_available, info.version))
                }
            }
        }

        ProvideAppLocals(
            repository = repository,
            libraryAccess = LibraryAccess(mediaAccess.granted, requestAndScan),
            addToPlaylist = { track -> playlistTracks = listOf(track) },
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(tokens.bg)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal)),
            ) {
                when (val state = boot) {
                    BootState.Loading -> SplashPane()
                    is BootState.Failed -> BootFailurePane(state.message)
                    BootState.Ready -> {
                        if (!completedOnboarding &&
                            settings.onboardingVersion < ONBOARDING_VERSION
                        ) {
                            OnboardingScreen(
                                repository = repository,
                                onDone = {
                                    completedOnboarding = true
                                    scope.launch {
                                        repository.updateSettings {
                                            it.put("onboardingVersion", ONBOARDING_VERSION)
                                        }.onFailure {
                                            repository.notify(it.message ?: "No se guardó el onboarding")
                                        }
                                    }
                                },
                            )
                        } else {
                            CiaccoAppShell(repository = repository)
                        }
                    }
                }

                SnackbarHost(
                    hostState = snackbar,
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .navigationBarsPadding()
                        .padding(start = 16.dp, end = 16.dp, bottom = 138.dp),
                ) { data ->
                    Snackbar(
                        snackbarData = data,
                        containerColor = tokens.surface2,
                        contentColor = tokens.ink,
                        actionColor = CiaccoTheme.bloom.accent,
                        dismissActionContentColor = tokens.inkSecondary,
                        shape = RoundedCornerShape(tokens.radii.md),
                    )
                }

                playlistTracks?.let { tracks ->
                    AddToPlaylistSheet(
                        tracks = tracks,
                        onDismiss = { playlistTracks = null },
                    )
                }
            }
        }
    }
}

@Composable
private fun CiaccoAppShell(repository: CoreRepository) {
    var backStack by rememberSaveable { mutableStateOf(listOf(ROUTE_HOME)) }
    val screenState = rememberSaveableStateHolder()
    val current = backStack.last()
    val rootTab = backStack.first()

    var nowPlayingOpen by rememberSaveable { mutableStateOf(false) }
    var queueSheetOpen by remember { mutableStateOf(false) }
    var eqSheetOpen by remember { mutableStateOf(false) }
    var sleepSheetOpen by remember { mutableStateOf(false) }

    fun entryKey(index: Int) = "$index:${backStack[index]}"

    val pendingStateRemovals = remember { mutableStateOf<List<String>>(emptyList()) }
    LaunchedEffect(pendingStateRemovals.value) {
        val toRemove = pendingStateRemovals.value
        if (toRemove.isEmpty()) return@LaunchedEffect
        delay(200L)
        toRemove.forEach { key ->
            val stillActive = backStack.indices.any { entryKey(it) == key }
            if (!stillActive) screenState.removeState(key)
        }
        pendingStateRemovals.value = emptyList()
    }

    val push: (String) -> Unit = { route ->
        if (route != backStack.last()) backStack = backStack + route
    }
    val pop: () -> Unit = {
        if (backStack.size > 1) {
            pendingStateRemovals.value = pendingStateRemovals.value + entryKey(backStack.lastIndex)
            backStack = backStack.dropLast(1)
        }
    }
    val goRoot: (String) -> Unit = { route ->
        val dropped = (1..backStack.lastIndex).map { entryKey(it) }
        if (dropped.isNotEmpty()) pendingStateRemovals.value = pendingStateRemovals.value + dropped
        backStack = listOf(route)
    }

    // Predictive back: collapse NowPlayingSheet first, then pop navigation stack.
    BackHandler(enabled = nowPlayingOpen || backStack.size > 1) {
        if (nowPlayingOpen) {
            nowPlayingOpen = false
        } else {
            pop()
        }
    }

    // Audio meters run strictly while Now Playing or Lyrics is visible & resumed (0% work otherwise).
    val meterRoute = nowPlayingOpen || current == ROUTE_LYRICS || current == ROUTE_LYRICS_STUDIO
    if (meterRoute) {
        LifecycleResumeEffect(repository) {
            repository.setNowPlayingVisible(true)
            onPauseOrDispose { repository.setNowPlayingVisible(false) }
        }
    }

    Box(Modifier.fillMaxSize()) {
        val currentEntry = entryKey(backStack.lastIndex) to current
        Crossfade(
            targetState = currentEntry,
            animationSpec = tween(durationMillis = 150, easing = CiaccoMotion.EaseOutQuint),
            label = "routeCrossfade",
        ) { (key, route) ->
            screenState.SaveableStateProvider(key) {
                when (route) {
                    ROUTE_LYRICS -> LyricsScreen(
                        onBack = pop,
                        onOpenStudio = { push(ROUTE_LYRICS_STUDIO) },
                    )

                    ROUTE_LYRICS_STUDIO -> LyricsStudioScreen(onBack = pop)

                    ROUTE_QR -> QrScannerScreen(
                        onBack = pop,
                        onPaired = {
                            pop()
                            repository.notify("PC emparejado")
                        },
                    )

                    else -> MainScaffold(
                        route = route,
                        rootTab = rootTab,
                        nowPlayingOpen = nowPlayingOpen,
                        repository = repository,
                        onNavigateRoot = goRoot,
                        onOpenSettings = { push(ROUTE_SETTINGS) },
                        onOpenNowPlaying = { nowPlayingOpen = true },
                        onOpenAlbum = { push(albumRoute(it)) },
                        onOpenRemoteAlbum = { pluginId, remoteId -> push(remoteAlbumRoute(pluginId, remoteId)) },
                        onOpenRemoteArtist = { providerId, remoteId, name -> push(remoteArtistRoute(providerId, remoteId, name)) },
                        onOpenArtist = { push(artistRoute(it)) },
                        onOpenGenre = { push(genreRoute(it)) },
                        onOpenCustomPlaylist = { push(customPlaylistRoute(it)) },
                        onOpenM3uPlaylist = { push(m3uPlaylistRoute(it)) },
                        onOpenQr = { push(ROUTE_QR) },
                        onBack = pop,
                    )
                }
            }
        }

        // Opaque full-screen slide overlay (zero fadeIn/fadeOut; NowPlayingSheet owns its opaque bg
        // so vertical drag-down reveals HomeScreen instead of a fixed black void).
        val sheetOffsetSpec = remember {
            spring<IntOffset>(dampingRatio = 0.88f, stiffness = 320f)
        }
        AnimatedVisibility(
            visible = nowPlayingOpen,
            enter = slideInVertically(
                animationSpec = sheetOffsetSpec,
                initialOffsetY = { it },
            ),
            exit = slideOutVertically(
                animationSpec = sheetOffsetSpec,
                targetOffsetY = { it },
            ),
        ) {
            NowPlayingSheet(
                onDismiss = { nowPlayingOpen = false },
                onOpenLyrics = {
                    nowPlayingOpen = false
                    push(ROUTE_LYRICS)
                },
                onOpenLyricsStudio = {
                    nowPlayingOpen = false
                    push(ROUTE_LYRICS_STUDIO)
                },
                onOpenQueue = { queueSheetOpen = true },
                onOpenEqualizer = { eqSheetOpen = true },
                onOpenSleepTimer = { sleepSheetOpen = true },
                onOpenArtist = { name -> push(artistRoute(name)) },
                onOpenAlbum = { key -> push(albumRoute(key)) },
            )
        }

        if (queueSheetOpen) {
            QueueSheet(onDismiss = { queueSheetOpen = false })
        }
        if (eqSheetOpen) {
            EqualizerSheet(onDismiss = { eqSheetOpen = false })
        }
        if (sleepSheetOpen) {
            SleepTimerSheet(onDismiss = { sleepSheetOpen = false })
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MainScaffold(
    route: String,
    rootTab: String,
    nowPlayingOpen: Boolean,
    repository: CoreRepository,
    onNavigateRoot: (String) -> Unit,
    onOpenSettings: () -> Unit,
    onOpenNowPlaying: () -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenRemoteAlbum: (String, String) -> Unit,
    onOpenRemoteArtist: (String, String, String) -> Unit,
    onOpenArtist: (String) -> Unit,
    onOpenGenre: (String) -> Unit,
    onOpenCustomPlaylist: (String) -> Unit,
    onOpenM3uPlaylist: (String) -> Unit,
    onOpenQr: () -> Unit,
    onBack: () -> Unit,
) {
    val tokens = CiaccoTheme.tokens
    val keyboardOpen = WindowInsets.isImeVisible
    val player by repository.player.collectAsStateWithLifecycle()
    val showChrome = !keyboardOpen && route != ROUTE_SETTINGS

    Scaffold(
        modifier = Modifier.imePadding(),
        containerColor = tokens.bg,
        contentWindowInsets = WindowInsets(0, 0, 0, 0),
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            // Content fills edge-to-edge behind the sleek bottom chrome.
            Box(modifier = Modifier.fillMaxSize()) {
                when {
                    route == ROUTE_HOME -> HomeScreen(
                        onOpenSettings = onOpenSettings,
                        onOpenAlbum = onOpenAlbum,
                        onOpenArtist = onOpenArtist,
                        onOpenCustomPlaylist = onOpenCustomPlaylist,
                        onOpenM3uPlaylist = onOpenM3uPlaylist,
                        onNavigateLibrary = { onNavigateRoot(ROUTE_LIBRARY) },
                        onOpenNowPlaying = onOpenNowPlaying,
                        allowBrandMotion = !nowPlayingOpen,
                    )

                    route == ROUTE_LIBRARY -> LibraryScreen(
                        onOpenSettings = onOpenSettings,
                        onOpenAlbum = onOpenAlbum,
                        onOpenArtist = onOpenArtist,
                        onOpenGenre = onOpenGenre,
                        onOpenCustomPlaylist = onOpenCustomPlaylist,
                        onOpenM3uPlaylist = onOpenM3uPlaylist,
                    )

                    route == ROUTE_SEARCH -> SearchScreen(
                        onOpenSettings = onOpenSettings,
                        onOpenAlbum = onOpenAlbum,
                        onOpenArtist = onOpenArtist,
                        onOpenGenre = onOpenGenre,
                        onNavigateRoot = onNavigateRoot,
                    )

                    route == ROUTE_SETTINGS -> SettingsScreen(
                        onBack = onBack,
                        onOpenQr = onOpenQr,
                        onOpenSearch = { onNavigateRoot(ROUTE_SEARCH) },
                    )

                    route.startsWith(ROUTE_ALBUM) -> AlbumDetailScreen(
                        albumKey = decodeArg(route.removePrefix(ROUTE_ALBUM)),
                        onBack = onBack,
                        onOpenArtist = onOpenArtist,
                    )

                    route.startsWith(ROUTE_REMOTE_ALBUM) -> {
                        val parts = route.removePrefix(ROUTE_REMOTE_ALBUM).split(':', limit = 2)
                        val identity = runCatching {
                            decodeArg(parts[0]) to decodeArg(parts[1])
                        }.getOrNull()
                        if (identity != null) RemoteAlbumDetailScreen(
                            pluginId = identity.first,
                            remoteId = identity.second,
                            onBack = onBack,
                        )
                    }

                    route.startsWith(ROUTE_REMOTE_ARTIST) -> {
                        val parts = route.removePrefix(ROUTE_REMOTE_ARTIST).split(':', limit = 3)
                        val identity = runCatching {
                            Triple(decodeArg(parts[0]), decodeArg(parts[1]), decodeArg(parts[2]))
                        }.getOrNull()
                        if (identity != null) ArtistDetailScreen(
                            name = identity.third,
                            providerId = identity.first,
                            remoteId = identity.second,
                            onBack = onBack,
                            onOpenAlbum = onOpenAlbum,
                            onOpenArtist = onOpenArtist,
                            onOpenRemoteAlbum = onOpenRemoteAlbum,
                            onOpenRemoteArtist = onOpenRemoteArtist,
                        )
                    }

                    route.startsWith(ROUTE_ARTIST) -> ArtistDetailScreen(
                        name = decodeArg(route.removePrefix(ROUTE_ARTIST)),
                        onBack = onBack,
                        onOpenAlbum = onOpenAlbum,
                        onOpenArtist = onOpenArtist,
                        onOpenRemoteAlbum = onOpenRemoteAlbum,
                        onOpenRemoteArtist = onOpenRemoteArtist,
                    )

                    route.startsWith(ROUTE_GENRE) -> GenreDetailScreen(
                        name = decodeArg(route.removePrefix(ROUTE_GENRE)),
                        onBack = onBack,
                        onOpenAlbum = onOpenAlbum,
                        onOpenArtist = onOpenArtist,
                    )

                    route.startsWith(ROUTE_CUSTOM_PLAYLIST) -> CustomPlaylistScreen(
                        playlistId = decodeArg(route.removePrefix(ROUTE_CUSTOM_PLAYLIST)),
                        onBack = onBack,
                    )

                    route.startsWith(ROUTE_M3U_PLAYLIST) -> M3uPlaylistScreen(
                        path = decodeArg(route.removePrefix(ROUTE_M3U_PLAYLIST)),
                        onBack = onBack,
                    )
                }
            }

            // Floating compact MiniPlayerBar over a clean edge-to-edge bottom navigation bar.
            if (showChrome) {
                Column(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth(),
                ) {
                    if (player.hasTrack) {
                        // Opaque backdrop strictly behind the 8.dp gap & 10.dp side margins so
                        // scrolled text never slices through between MiniPlayerBar and nav bar.
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(tokens.bg)
                                .padding(top = 4.dp, bottom = 8.dp),
                        ) {
                            MiniPlayerBar(
                                player = player,
                                onOpen = onOpenNowPlaying,
                                onToggle = repository::toggle,
                                onNext = repository::next,
                                onPrevious = repository::previous,
                                repository = repository,
                            )
                        }
                    }
                    CiaccoBottomNavBar(
                        selected = rootTab,
                        onSelect = onNavigateRoot,
                    )
                }
            }
        }
    }
}

private data class DockDestination(
    val route: String,
    val labelRes: Int,
    val activeIcon: ImageVector,
    val inactiveIcon: ImageVector,
)

private val DOCK_DESTINATIONS = listOf(
    DockDestination(ROUTE_HOME, R.string.nav_home, Icons.Rounded.Home, Icons.Outlined.Home),
    DockDestination(ROUTE_LIBRARY, R.string.nav_library, Icons.Rounded.LibraryMusic, Icons.Outlined.LibraryMusic),
    DockDestination(ROUTE_SEARCH, R.string.nav_search, Icons.Rounded.Search, Icons.Outlined.Search),
)

/**
 * Clean edge-to-edge bottom navigation bar (`Inicio · Biblioteca · Buscar`).
 * Apple Music / YouTube Music proportions: solid opaque surface + subtle top hairline,
 * vertical icon + label destinations, zero stacked capsules or text bleed-through.
 */
@Composable
private fun CiaccoBottomNavBar(
    selected: String,
    onSelect: (String) -> Unit,
) {
    val tokens = CiaccoTheme.tokens
    val barBg = if (tokens.dark) Color(0xFF0B0B0D) else Color(0xFFF7F7F8)
    val hairline = if (tokens.dark) Color.White.copy(alpha = 0.08f)
    else Color.Black.copy(alpha = 0.08f)
    val activeTint = tokens.ink
    val inactiveTint = if (tokens.dark) Color.White.copy(alpha = 0.50f)
    else Color.Black.copy(alpha = 0.48f)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(barBg)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = {},
            )
            .navigationBarsPadding(),
    ) {
        HorizontalDivider(thickness = 0.5.dp, color = hairline)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(56.dp)
                .selectableGroup(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            DOCK_DESTINATIONS.forEach { dest ->
                val active = dest.route == selected
                val tint by animateColorAsState(
                    targetValue = if (active) activeTint else inactiveTint,
                    animationSpec = CiaccoMotion.FadeColorSpec,
                    label = "navTint",
                )
                val interaction = remember { MutableInteractionSource() }

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .height(56.dp)
                        .pressScale(interaction, pressedScale = 0.92f)
                        .selectable(
                            selected = active,
                            interactionSource = interaction,
                            indication = null,
                            role = Role.Tab,
                            onClick = { onSelect(dest.route) },
                        ),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Icon(
                        imageVector = if (active) dest.activeIcon else dest.inactiveIcon,
                        contentDescription = null,
                        tint = tint,
                        modifier = Modifier.size(24.dp),
                    )
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = stringResource(dest.labelRes),
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontSize = 10.5.sp,
                            lineHeight = 12.sp,
                            letterSpacing = 0.1.sp,
                        ),
                        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                        color = tint,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

@Composable
private fun SplashPane() {
    val tokens = CiaccoTheme.tokens
    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        CiaccoBrandMark(
            markSize = 44.dp,
            live = false,
            wordmarkColor = tokens.ink,
        )
        Spacer(Modifier.height(18.dp))
        CircularProgressIndicator(
            strokeWidth = 2.dp,
            color = tokens.inkMuted,
            modifier = Modifier.size(22.dp),
        )
    }
}

@Composable
private fun BootFailurePane(message: String) {
    val tokens = CiaccoTheme.tokens
    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        CiaccoBrandMark(
            markSize = 38.dp,
            live = false,
            wordmarkColor = tokens.ink,
        )
        Spacer(Modifier.height(18.dp))
        Text(
            text = stringResource(R.string.error_core_boot, message),
            style = MaterialTheme.typography.bodyLarge,
            color = tokens.inkSecondary,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(12.dp))
        Text(
            text = "Comprueba que el APK incluye la librería nativa y vuelve a instalarlo.",
            style = MaterialTheme.typography.bodySmall,
            color = tokens.inkMuted,
            textAlign = TextAlign.Center,
        )
    }
}

// --- Media permission -----------------------------------------------------

private class MediaAccessState(
    private val context: Context,
    initial: Boolean,
) {
    var granted by mutableStateOf(initial)

    fun refresh() {
        granted = mediaGranted(context)
    }
}

@Composable
private fun rememberMediaAccess(): MediaAccessState {
    val context = LocalContext.current
    val state = remember(context) { MediaAccessState(context, mediaGranted(context)) }
    val owner = LocalLifecycleOwner.current
    DisposableEffect(owner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) state.refresh()
        }
        owner.lifecycle.addObserver(observer)
        onDispose { owner.lifecycle.removeObserver(observer) }
    }
    return state
}

private fun mediaGranted(context: Context): Boolean {
    val permission = if (Build.VERSION.SDK_INT >= 33) {
        Manifest.permission.READ_MEDIA_AUDIO
    } else {
        Manifest.permission.READ_EXTERNAL_STORAGE
    }
    return ContextCompat.checkSelfPermission(context, permission) ==
        PackageManager.PERMISSION_GRANTED
}

private fun mediaPermissions(): Array<String> =
    arrayOf(
        if (Build.VERSION.SDK_INT >= 33) Manifest.permission.READ_MEDIA_AUDIO
        else Manifest.permission.READ_EXTERNAL_STORAGE,
    )
