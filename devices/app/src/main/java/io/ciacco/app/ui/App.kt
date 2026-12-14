package io.ciacco.app.ui

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Environment
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.LibraryMusic
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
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
import io.ciacco.app.core.PlayerSnapshot
import io.ciacco.app.core.Track
import io.ciacco.app.ui.theme.CiaccoTheme
import java.util.Base64
import kotlinx.coroutines.launch

const val ROUTE_HOME = "home"
const val ROUTE_LIBRARY = "library"
const val ROUTE_SEARCH = "search"
const val ROUTE_SETTINGS = "settings"
const val ROUTE_NOW_PLAYING = "now"
const val ROUTE_LYRICS = "lyrics"
const val ROUTE_LYRICS_STUDIO = "lyrics-studio"
const val ROUTE_QR = "qr"
private const val ROUTE_ALBUM = "album:"
private const val ROUTE_ARTIST = "artist:"
private const val ROUTE_GENRE = "genre:"
private const val ROUTE_CUSTOM_PLAYLIST = "custom:"
private const val ROUTE_M3U_PLAYLIST = "m3u:"
private const val ONBOARDING_VERSION = 1

private fun encodeArg(value: String): String =
    Base64.getUrlEncoder().withoutPadding().encodeToString(value.toByteArray())

private fun decodeArg(value: String): String =
    String(Base64.getUrlDecoder().decode(value))

fun albumRoute(key: String) = ROUTE_ALBUM + encodeArg(key)
fun artistRoute(name: String) = ROUTE_ARTIST + encodeArg(name)
fun genreRoute(name: String) = ROUTE_GENRE + encodeArg(name)
fun customPlaylistRoute(id: String) = ROUTE_CUSTOM_PLAYLIST + encodeArg(id)
fun m3uPlaylistRoute(path: String) = ROUTE_M3U_PLAYLIST + encodeArg(path)

@Composable
fun CiaccoRoot(container: AppContainer) {
    val repository = container.repository
    val context = LocalContext.current
    val settings by repository.settings.collectAsStateWithLifecycle()
    val coverAccent by repository.coverAccent.collectAsStateWithLifecycle()
    CiaccoTheme(settings = settings, coverAccent = coverAccent) {
        val boot by repository.boot.collectAsStateWithLifecycle()
        val snackbar = remember { SnackbarHostState() }
        var completedOnboarding by rememberSaveable { mutableStateOf(false) }
        var playlistTrack by remember { mutableStateOf<Track?>(null) }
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
            addToPlaylist = { playlistTrack = it },
        ) {
            Box(
                Modifier.fillMaxSize()
                    .background(MaterialTheme.colorScheme.background)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal)),
            ) {
                when (val state = boot) {
                    BootState.Loading -> SplashPane()
                    is BootState.Failed -> BootFailurePane(state.message)
                    BootState.Ready -> {
                        if (!completedOnboarding &&
                            repository.settings.value.onboardingVersion < ONBOARDING_VERSION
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
                            CiaccoNavigation(repository = repository)
                        }
                    }
                }
                SnackbarHost(
                    hostState = snackbar,
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .navigationBarsPadding()
                        .padding(horizontal = 16.dp, vertical = 92.dp),
                )
                playlistTrack?.let { track ->
                    AddToPlaylistSheet(
                        tracks = listOf(track),
                        onDismiss = { playlistTrack = null },
                    )
                }
            }
        }
    }
}

@Composable
private fun CiaccoNavigation(repository: CoreRepository) {
    var backStack by rememberSaveable { mutableStateOf(listOf(ROUTE_HOME)) }
    val screenState = rememberSaveableStateHolder()
    val current = backStack.last()
    val rootTab = backStack.first()
    // An album can be reached again through its artist. Each stack entry needs its own scroll state.
    fun entryKey(index: Int) = "$index:${backStack[index]}"
    val push: (String) -> Unit = { route ->
        if (route != backStack.last()) backStack = backStack + route
    }
    val pop: () -> Unit = {
        if (backStack.size > 1) {
            screenState.removeState(entryKey(backStack.lastIndex))
            backStack = backStack.dropLast(1)
        }
    }
    val goRoot: (String) -> Unit = { route ->
        // Keep the four tabs, not every detail screen the user has ever visited.
        for (index in 1..backStack.lastIndex) screenState.removeState(entryKey(index))
        backStack = listOf(route)
    }
    BackHandler(enabled = backStack.size > 1) { pop() }

    // Keep one high-rate sampler across the player and lyrics, never behind another app.
    if (current == ROUTE_NOW_PLAYING || current == ROUTE_LYRICS || current == ROUTE_LYRICS_STUDIO) {
        LifecycleResumeEffect(repository) {
            repository.setNowPlayingVisible(true)
            onPauseOrDispose { repository.setNowPlayingVisible(false) }
        }
    }
    screenState.SaveableStateProvider(entryKey(backStack.lastIndex)) {
        when {
            current == ROUTE_NOW_PLAYING -> NowPlayingScreen(
                onBack = pop,
                onOpenLyrics = { push(ROUTE_LYRICS) },
                onOpenLyricsStudio = { push(ROUTE_LYRICS_STUDIO) },
            )
            current == ROUTE_LYRICS -> LyricsScreen(onBack = pop)
            current == ROUTE_LYRICS_STUDIO -> LyricsScreen(onBack = pop, startInStudio = true)
            current == ROUTE_QR -> QrScannerScreen(
                onBack = pop,
                onPaired = {
                    pop()
                    repository.notify("PC emparejado")
                },
            )
            else -> MainShell(
                route = current,
                rootTab = rootTab,
                repository = repository,
                onNavigateRoot = goRoot,
                onOpenNowPlaying = { push(ROUTE_NOW_PLAYING) },
                onOpenAlbum = { push(albumRoute(it)) },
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

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MainShell(
    route: String,
    rootTab: String,
    repository: CoreRepository,
    onNavigateRoot: (String) -> Unit,
    onOpenNowPlaying: () -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit,
    onOpenGenre: (String) -> Unit,
    onOpenCustomPlaylist: (String) -> Unit,
    onOpenM3uPlaylist: (String) -> Unit,
    onOpenQr: () -> Unit,
    onBack: () -> Unit,
) {
    val keyboardOpen = WindowInsets.isImeVisible
    Scaffold(
        modifier = Modifier.imePadding(),
        containerColor = MaterialTheme.colorScheme.background,
        contentWindowInsets = WindowInsets(0, 0, 0, 0),
        bottomBar = {
            // Let the keyboard replace the dock; never squeeze both above the results.
            if (!keyboardOpen) Column {
                val player by repository.player.collectAsStateWithLifecycle()
                if (player.hasTrack) {
                    MiniPlayerBar(
                        player = player,
                        onOpen = onOpenNowPlaying,
                        onToggle = repository::toggle,
                        onNext = repository::next,
                    )
                }
                CiaccoBottomBar(
                    selected = rootTab,
                    onSelect = onNavigateRoot,
                )
            }
        },
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding).arrive(route)) {
            when {
                route == ROUTE_HOME -> HomeScreen(
                    onOpenAlbum = onOpenAlbum,
                    onOpenArtist = onOpenArtist,
                    onOpenCustomPlaylist = onOpenCustomPlaylist,
                    onOpenM3uPlaylist = onOpenM3uPlaylist,
                    onNavigateLibrary = { onNavigateRoot(ROUTE_LIBRARY) },
                    onOpenNowPlaying = onOpenNowPlaying,
                )
                route == ROUTE_LIBRARY -> LibraryScreen(
                    onOpenAlbum = onOpenAlbum,
                    onOpenArtist = onOpenArtist,
                    onOpenGenre = onOpenGenre,
                    onOpenCustomPlaylist = onOpenCustomPlaylist,
                    onOpenM3uPlaylist = onOpenM3uPlaylist,
                )
                route == ROUTE_SEARCH -> SearchScreen(
                    onOpenAlbum = onOpenAlbum,
                    onOpenArtist = onOpenArtist,
                    onOpenGenre = onOpenGenre,
                    onNavigateRoot = onNavigateRoot,
                )
                route == ROUTE_SETTINGS -> SettingsScreen(onOpenQr = onOpenQr, onOpenSearch = { onNavigateRoot(ROUTE_SEARCH) })
                route.startsWith(ROUTE_ALBUM) -> AlbumDetailScreen(
                    albumKey = decodeArg(route.removePrefix(ROUTE_ALBUM)),
                    onBack = onBack,
                    onOpenArtist = onOpenArtist,
                )
                route.startsWith(ROUTE_ARTIST) -> ArtistDetailScreen(
                    name = decodeArg(route.removePrefix(ROUTE_ARTIST)),
                    onBack = onBack,
                    onOpenAlbum = onOpenAlbum,
                    onOpenArtist = onOpenArtist,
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
                else -> HomeScreen(
                    onOpenAlbum = onOpenAlbum,
                    onOpenArtist = onOpenArtist,
                    onOpenCustomPlaylist = onOpenCustomPlaylist,
                    onOpenM3uPlaylist = onOpenM3uPlaylist,
                    onNavigateLibrary = { onNavigateRoot(ROUTE_LIBRARY) },
                    onOpenNowPlaying = onOpenNowPlaying,
                )
            }
        }
    }
}

private data class BottomItem(val route: String, val label: Int, val icon: ImageVector)

@Composable
private fun CiaccoBottomBar(selected: String, onSelect: (String) -> Unit) {
    val items = listOf(
        BottomItem(ROUTE_HOME, R.string.nav_home, Icons.Outlined.Home),
        BottomItem(ROUTE_LIBRARY, R.string.nav_library, Icons.Outlined.LibraryMusic),
        BottomItem(ROUTE_SEARCH, R.string.nav_search, Icons.Outlined.Search),
        BottomItem(ROUTE_SETTINGS, R.string.nav_settings, Icons.Outlined.Settings),
    )
    Surface(color = MaterialTheme.colorScheme.surfaceContainerLow) {
        Column(Modifier.navigationBarsPadding()) {
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Row(Modifier.fillMaxWidth().selectableGroup().heightIn(min = 64.dp)) {
                for (item in items) {
                    val active = item.route == selected
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .heightIn(min = 56.dp)
                            .selectable(
                                selected = active,
                                role = Role.Tab,
                                onClick = { onSelect(item.route) },
                            )
                            .padding(top = 7.dp, bottom = 6.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        SelectionLine(active, 24.dp)
                        Spacer(Modifier.height(5.dp))
                        Icon(
                            imageVector = item.icon,
                            contentDescription = null,
                            tint = if (active) MaterialTheme.colorScheme.primary
                            else MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(24.dp).playbackScale(active),
                        )
                        Spacer(Modifier.height(3.dp))
                        Text(
                            text = stringResource(item.label),
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                            overflow = TextOverflow.Ellipsis,
                            color = if (active) MaterialTheme.colorScheme.primary
                            else MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SplashPane() {
    Column(
        modifier = Modifier.fillMaxSize().statusBarsPadding(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            text = "Ciacco",
            style = MaterialTheme.typography.displayLarge,
            letterSpacing = (-1).sp,
        )
        Spacer(Modifier.height(10.dp))
        Text(
            text = stringResource(R.string.loading),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(20.dp))
        CircularProgressIndicator(
            strokeWidth = 2.dp,
            modifier = Modifier.size(24.dp),
            color = MaterialTheme.colorScheme.primary,
        )
    }
}

@Composable
private fun BootFailurePane(message: String) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            text = "Ciacco",
            style = MaterialTheme.typography.displaySmall,
        )
        Spacer(Modifier.height(18.dp))
        Text(
            text = stringResource(R.string.error_core_boot, message),
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(18.dp))
        Text(
            text = "Comprueba que el APK incluye la librería arm64 y vuelve a instalarlo.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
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
