package io.ciacco.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Extension
import androidx.compose.material.icons.rounded.GridView
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.QrCode2
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.ciacco.app.R
import io.ciacco.app.core.CoreRepository
import io.ciacco.app.ui.theme.LocalReducedMotion
import kotlinx.coroutines.launch

private data class OnboardingPage(
    val title: Int,
    val body: Int,
    val icon: ImageVector,
    val index: String,
    val isPluginsPage: Boolean = false,
)

@Composable
fun OnboardingScreen(repository: CoreRepository, onDone: () -> Unit) {
    val pages = listOf(
        OnboardingPage(
            R.string.onboarding_title_1,
            R.string.onboarding_body_1,
            Icons.Rounded.MusicNote,
            "01",
        ),
        OnboardingPage(
            R.string.onboarding_title_2,
            R.string.onboarding_body_2,
            Icons.Rounded.GridView,
            "02",
        ),
        OnboardingPage(
            R.string.onboarding_title_3,
            R.string.onboarding_body_3,
            Icons.Rounded.QrCode2,
            "03",
        ),
        OnboardingPage(
            R.string.onboarding_title_4,
            R.string.onboarding_body_4,
            Icons.Rounded.Extension,
            "04",
            isPluginsPage = true,
        ),
    )
    val pagerState = rememberPagerState(pageCount = { pages.size })
    val scope = rememberCoroutineScope()
    val reduced = LocalReducedMotion.current
    fun goTo(page: Int) {
        if (page !in pages.indices || pagerState.isScrollInProgress) return
        scope.launch {
            if (reduced) pagerState.scrollToPage(page) else pagerState.animateScrollToPage(page)
        }
    }
    BackHandler(enabled = pagerState.currentPage > 0) { goTo(pagerState.currentPage - 1) }
    val settings by repository.settings.collectAsStateWithLifecycle()
    val installedPlugins by repository.plugins.collectAsStateWithLifecycle()
    val marketplace by repository.marketplace.collectAsStateWithLifecycle()
    val marketplaceLoading by repository.marketplaceLoading.collectAsStateWithLifecycle()
    val marketplaceError by repository.marketplaceError.collectAsStateWithLifecycle()

    var autoFetched by remember { mutableStateOf(false) }
    var urlInput by remember { mutableStateOf("") }
    var installing by remember { mutableStateOf(false) }

    LaunchedEffect(pagerState.currentPage) {
        if (pages[pagerState.currentPage].isPluginsPage && !autoFetched) {
            autoFetched = true
            repository.fetchMarketplace()
        }
    }

    Column(
        Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding(),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(start = 24.dp, end = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Ciacco",
                style = MaterialTheme.typography.titleLarge,
            )
            Spacer(Modifier.weight(1f))
            TextButton(onClick = onDone) {
                Text(stringResource(R.string.onboarding_skip))
            }
        }

        HorizontalPager(
            state = pagerState,
            modifier = Modifier.fillMaxWidth().weight(1f),
        ) { page ->
            val item = pages[page]
            if (!item.isPluginsPage) {
                BoxWithConstraints(Modifier.fillMaxSize()) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .verticalScroll(rememberScrollState())
                            .heightIn(min = maxHeight)
                            .padding(horizontal = 28.dp, vertical = 12.dp)
                            .arrive(page),
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text(
                            text = item.index,
                            style = MaterialTheme.typography.labelMedium,
                            letterSpacing = 0.sp,
                            color = MaterialTheme.colorScheme.primary,
                        )
                        Spacer(Modifier.height(14.dp))
                        Box(
                            modifier = Modifier
                                .size(96.dp)
                                .background(
                                    MaterialTheme.colorScheme.surfaceContainerHigh,
                                    RoundedCornerShape(18.dp),
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = item.icon,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(46.dp),
                            )
                        }
                        Spacer(Modifier.height(30.dp))
                        Text(
                            text = stringResource(item.title),
                            modifier = Modifier.semantics { heading() },
                            style = MaterialTheme.typography.displaySmall,
                            letterSpacing = (-0.6).sp,
                        )
                        Spacer(Modifier.height(14.dp))
                        Text(
                            text = stringResource(item.body),
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            } else {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(horizontal = 24.dp, vertical = 8.dp),
                ) {
                    Text(
                        text = item.index,
                        style = MaterialTheme.typography.labelMedium,
                        letterSpacing = 0.sp,
                        color = MaterialTheme.colorScheme.primary,
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = stringResource(item.title),
                        style = MaterialTheme.typography.headlineMedium,
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = stringResource(item.body),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(12.dp))
                    OutlinedTextField(
                        value = urlInput,
                        onValueChange = { urlInput = it },
                        label = { Text("URL de registry.json o plugin (.zip / manifest.json)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(6.dp),
                    )
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(
                            onClick = {
                                val url = urlInput.trim()
                                if (url.isNotEmpty()) {
                                    val next = (settings.pluginRegistries + url).distinct()
                                    scope.launch {
                                        repository.setPluginRegistries(next)
                                            .onSuccess { urlInput = "" }
                                            .onFailure { repository.notify(it.message ?: "No se pudo añadir el catálogo") }
                                    }
                                }
                            },
                            enabled = urlInput.isNotBlank() && !marketplaceLoading,
                        ) {
                            Text("Añadir catálogo")
                        }
                        Button(
                            onClick = {
                                val url = urlInput.trim()
                                if (url.isNotEmpty() && !installing) {
                                    installing = true
                                    scope.launch {
                                        repository.installPlugin(url)
                                            .onSuccess {
                                                urlInput = ""
                                                repository.notify("Plugin instalado: ${it.name}")
                                            }
                                            .onFailure { repository.notify(it.message ?: "Error al instalar") }
                                        installing = false
                                    }
                                }
                            },
                            enabled = urlInput.isNotBlank() && !installing,
                        ) {
                            Text("Instalar URL")
                        }
                    }
                    Spacer(Modifier.height(12.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Catálogo",
                            style = MaterialTheme.typography.titleSmall,
                            modifier = Modifier.weight(1f),
                        )
                        TextButton(
                            onClick = { scope.launch { repository.fetchMarketplace() } },
                            enabled = !marketplaceLoading,
                        ) {
                            Text("Actualizar")
                        }
                    }
                    if (marketplaceLoading) {
                        Row(
                            modifier = Modifier.padding(vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                            Spacer(Modifier.width(10.dp))
                            Text(
                                "Consultando catálogos…",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    marketplaceError?.let { err ->
                        Text(
                            text = err,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.error,
                        )
                    }
                    LazyColumn(
                        modifier = Modifier.fillMaxWidth().weight(1f),
                    ) {
                        if (!marketplaceLoading && marketplace.isEmpty()) {
                            item {
                                Text(
                                    text = if (settings.pluginRegistries.isEmpty()) {
                                        "Sin catálogos configurados por defecto. Pega una URL arriba o salta este paso."
                                    } else {
                                        "El catálogo no devolvió entradas."
                                    },
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.padding(vertical = 8.dp),
                                )
                            }
                        }
                        items(marketplace, key = { it.id }) { entry ->
                            val isInstalled = installedPlugins.any { it.id == entry.id }
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(Modifier.weight(1f).padding(end = 8.dp)) {
                                    Text(
                                        text = "${entry.name} · v${entry.version}",
                                        style = MaterialTheme.typography.titleSmall,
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
                                        if (!installing) {
                                            installing = true
                                            scope.launch {
                                                repository.installPlugin(entry.downloadUrl, entry.sha256)
                                                    .onSuccess { repository.notify("Instalado: ${it.name}") }
                                                    .onFailure { repository.notify(it.message ?: "Error al instalar") }
                                                installing = false
                                            }
                                        }
                                    },
                                    enabled = !isInstalled && !installing,
                                ) {
                                    Text(if (isInstalled) "Instalado" else "Instalar")
                                }
                            }
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        }
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                        TextButton(onClick = onDone) {
                            Text("Saltar por ahora")
                        }
                    }
                }
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 28.dp)
                .padding(bottom = 18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                pages.forEachIndexed { index, _ ->
                    Box(
                        Modifier
                            .width(if (index == pagerState.currentPage) 22.dp else 8.dp)
                            .height(3.dp)
                            .background(
                                if (index == pagerState.currentPage) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    MaterialTheme.colorScheme.outlineVariant
                                },
                                RoundedCornerShape(2.dp),
                            ),
                    )
                }
            }
            Spacer(Modifier.weight(1f))
            val last = pagerState.currentPage == pages.lastIndex
            Button(
                onClick = {
                    if (last) {
                        onDone()
                    } else {
                        goTo(pagerState.currentPage + 1)
                    }
                },
                shape = RoundedCornerShape(6.dp),
            ) {
                Text(
                    stringResource(
                        if (last) R.string.onboarding_start else R.string.onboarding_next,
                    ),
                )
            }
        }
    }
}
