package io.ciacco.app.ui.screens

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.NotificationsActive
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.app.NotificationManagerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.ui.components.CiaccoBrandMark
import io.ciacco.app.ui.components.CiaccoGhostButton
import io.ciacco.app.ui.components.CiaccoPrimaryButton
import io.ciacco.app.ui.components.CiaccoTonalButton
import io.ciacco.app.ui.components.CoverBloomBackdrop
import io.ciacco.app.ui.components.LocalLibraryAccess
import io.ciacco.app.ui.theme.CiaccoTheme
import io.ciacco.app.ui.theme.CiaccoType
import kotlinx.coroutines.launch

private data class OnboardingPage(
    val eyebrow: String,
    val title: String,
    val body: String,
    val icon: ImageVector,
    val isPermissionStep: Boolean = false,
)

@Composable
fun OnboardingScreen(
    repository: CoreRepository,
    onDone: () -> Unit,
) {
    val context = LocalContext.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val access = LocalLibraryAccess.current
    val library by repository.library.collectAsStateWithLifecycle()
    val player by repository.player.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()

    var notificationsGranted by remember {
        mutableStateOf(NotificationManagerCompat.from(context).areNotificationsEnabled())
    }
    val notificationLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { notificationsGranted = NotificationManagerCompat.from(context).areNotificationsEnabled() }

    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner, context) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                notificationsGranted = NotificationManagerCompat.from(context).areNotificationsEnabled()
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    val pages = listOf(
        OnboardingPage(
            eyebrow = "Ciacco v6",
            title = "Tu música,\nsin ruido.",
            body = "Reproductor nativo con motor Rust, letras sincronizadas letra por letra y luz viva derivada de cada portada.",
            icon = Icons.Rounded.AutoAwesome,
        ),
        OnboardingPage(
            eyebrow = "Permisos esenciales",
            title = "Biblioteca y\ncontroles",
            body = "Ciacco indexa /Music directamente en tu teléfono y usa notificaciones para mostrar la reproducción en el sistema y Dynamic Island.",
            icon = Icons.Rounded.FolderOpen,
            isPermissionStep = true,
        ),
        OnboardingPage(
            eyebrow = "Red local",
            title = "Sincroniza y\nexpande",
            body = "Empareja con Ciacco Desktop por QR para espejar tu biblioteca, delegar alineado de letras o activar plugins.",
            icon = Icons.Rounded.Sync,
        ),
    )
    val pagerState = rememberPagerState(pageCount = { pages.size })

    Box(Modifier.fillMaxSize()) {
        CoverBloomBackdrop(
            palette = bloom,
            playing = true,
            intensity = "subtle",
            style = "bokeh",
            modifier = Modifier.fillMaxSize(),
        )

        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 18.dp),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                CiaccoBrandMark(
                    markSize = 28.dp,
                    live = player.playing,
                    wordmarkColor = tokens.ink,
                    isHeading = true,
                )
                Spacer(Modifier.weight(1f))
                if (pagerState.currentPage < pages.lastIndex) {
                    CiaccoGhostButton(
                        label = stringResource(R.string.onboarding_skip),
                        onClick = onDone,
                        contentColor = tokens.inkSecondary,
                    )
                }
            }

            HorizontalPager(
                state = pagerState,
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
            ) { index ->
                val page = pages[index]
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(horizontal = 8.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    Box(
                        modifier = Modifier
                            .size(92.dp)
                            .clip(CircleShape)
                            .background(
                                Brush.radialGradient(
                                    listOf(
                                        bloom.primary.copy(alpha = 0.28f),
                                        tokens.glass,
                                    ),
                                ),
                            )
                            .border(0.75.dp, tokens.glassStroke, CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        val allGranted = page.isPermissionStep && access.granted && notificationsGranted
                        Icon(
                            imageVector = if (allGranted) Icons.Rounded.Check else page.icon,
                            contentDescription = null,
                            tint = if (allGranted) tokens.success else tokens.ink,
                            modifier = Modifier.size(38.dp),
                        )
                    }

                    Spacer(Modifier.height(34.dp))
                    Text(
                        text = page.eyebrow.uppercase(),
                        style = CiaccoType.eyebrow,
                        color = bloom.accent,
                    )
                    Spacer(Modifier.height(10.dp))
                    Text(
                        text = page.title,
                        style = CiaccoType.displayHero,
                        color = tokens.ink,
                        textAlign = TextAlign.Center,
                    )
                    Spacer(Modifier.height(14.dp))
                    Text(
                        text = page.body,
                        style = MaterialTheme.typography.bodyLarge,
                        color = tokens.inkSecondary,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.padding(horizontal = 8.dp),
                    )

                    if (page.isPermissionStep) {
                        Spacer(Modifier.height(26.dp))
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            if (access.granted) {
                                Row(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(tokens.radii.pill))
                                        .background(tokens.glassStrong)
                                        .border(0.75.dp, tokens.success.copy(alpha = 0.45f), RoundedCornerShape(tokens.radii.pill))
                                        .padding(horizontal = 16.dp, vertical = 10.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Icon(
                                        Icons.Rounded.LibraryMusic,
                                        contentDescription = null,
                                        tint = tokens.success,
                                        modifier = Modifier.size(18.dp),
                                    )
                                    Spacer(Modifier.width(8.dp))
                                    Text(
                                        text = if (library.tracks.isEmpty()) {
                                            "Audio concedido · listo para escanear"
                                        } else {
                                            if (library.tracks.size == 1) "1 pista indexada"
                                            else "${library.tracks.size} pistas indexadas"
                                        },
                                        style = MaterialTheme.typography.labelMedium,
                                        color = tokens.ink,
                                    )
                                }
                                if (library.tracks.isEmpty()) {
                                    CiaccoTonalButton(
                                        label = stringResource(R.string.action_scan_library),
                                        onClick = access.requestAndScan,
                                    )
                                }
                            } else {
                                CiaccoTonalButton(
                                    label = "Permitir música y escanear /Music",
                                    icon = Icons.Rounded.FolderOpen,
                                    onClick = access.requestAndScan,
                                )
                            }

                            if (Build.VERSION.SDK_INT >= 33) {
                                if (notificationsGranted) {
                                    Row(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(tokens.radii.pill))
                                            .background(tokens.glassStrong)
                                            .border(0.75.dp, tokens.success.copy(alpha = 0.45f), RoundedCornerShape(tokens.radii.pill))
                                            .padding(horizontal = 16.dp, vertical = 9.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Icon(
                                            Icons.Rounded.NotificationsActive,
                                            contentDescription = null,
                                            tint = tokens.success,
                                            modifier = Modifier.size(16.dp),
                                        )
                                        Spacer(Modifier.width(8.dp))
                                        Text(
                                            text = "Controles multimedia activos",
                                            style = MaterialTheme.typography.labelMedium,
                                            color = tokens.ink,
                                        )
                                    }
                                } else {
                                    CiaccoTonalButton(
                                        label = "Permitir notificaciones (Dynamic Island)",
                                        icon = Icons.Rounded.NotificationsActive,
                                        onClick = { notificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS) },
                                    )
                                }
                            }
                        }
                    }
                }
            }

            // Minimal dot indicator
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 22.dp),
                horizontalArrangement = Arrangement.Center,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                repeat(pages.size) { idx ->
                    val active = idx == pagerState.currentPage
                    Box(
                        modifier = Modifier
                            .padding(horizontal = 4.dp)
                            .height(6.dp)
                            .width(if (active) 24.dp else 6.dp)
                            .clip(CircleShape)
                            .background(if (active) tokens.ink else tokens.glassStrong),
                    )
                }
            }

            val isLast = pagerState.currentPage == pages.lastIndex
            CiaccoPrimaryButton(
                label = if (isLast) {
                    stringResource(R.string.onboarding_start)
                } else {
                    stringResource(R.string.onboarding_next)
                },
                onClick = {
                    if (isLast) {
                        onDone()
                    } else {
                        scope.launch {
                            pagerState.animateScrollToPage(pagerState.currentPage + 1)
                        }
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
        }
    }
}
