package io.ciacco.app.ui.screens

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.mlkit.vision.MlKitAnalyzer
import androidx.camera.view.PreviewView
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CameraAlt
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.mlkit.vision.barcode.BarcodeScannerOptions
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.common.Barcode
import io.ciacco.app.R
import io.ciacco.app.sync.SyncScheduler
import io.ciacco.app.ui.components.CiaccoGhostButton
import io.ciacco.app.ui.components.CiaccoHeader
import io.ciacco.app.ui.components.CiaccoPrimaryButton
import io.ciacco.app.ui.components.CiaccoTonalButton
import io.ciacco.app.ui.components.GlassCard
import io.ciacco.app.ui.components.LocalRepository
import io.ciacco.app.ui.theme.CiaccoTheme
import java.util.concurrent.Executors
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine

@Composable
fun QrScannerScreen(
    onBack: () -> Unit,
    onPaired: () -> Unit,
) {
    val context = LocalContext.current
    val repository = LocalRepository.current
    val tokens = CiaccoTheme.tokens
    val bloom = CiaccoTheme.bloom
    val scope = rememberCoroutineScope()
    val lifecycleOwner = LocalLifecycleOwner.current

    var granted by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }
    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted = it }

    LaunchedEffect(Unit) {
        if (!granted) permissionLauncher.launch(Manifest.permission.CAMERA)
    }

    var manual by rememberSaveable { mutableStateOf(false) }
    var manualUrl by rememberSaveable { mutableStateOf("") }
    var manualToken by rememberSaveable { mutableStateOf("") }
    var pairing by remember { mutableStateOf(false) }
    var handled by remember { mutableStateOf(false) }
    var cameraError by remember { mutableStateOf<String?>(null) }
    var cameraProvider by remember { mutableStateOf<ProcessCameraProvider?>(null) }

    val previewView = remember {
        PreviewView(context).apply {
            implementationMode = PreviewView.ImplementationMode.COMPATIBLE
            scaleType = PreviewView.ScaleType.FILL_CENTER
        }
    }
    val barcodeScanner = remember {
        BarcodeScanning.getClient(
            BarcodeScannerOptions.Builder()
                .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
                .build(),
        )
    }
    val analysisExecutor = remember { Executors.newSingleThreadExecutor() }

    fun acceptPayload(raw: String) {
        if (pairing || handled) return
        val parsed = parsePairingPayload(raw)
        if (parsed == null) {
            repository.notify("QR no reconocido. Usa el código manual de Ajustes.")
            return
        }
        pairing = true
        handled = true
        scope.launch {
            repository.pair(parsed.first, parsed.second)
                .onSuccess {
                    SyncScheduler(context).scheduleIfEnabled()
                    onPaired()
                }
                .onFailure {
                    repository.notify(it.message ?: "No se pudo emparejar")
                    pairing = false
                    delay(1800)
                    handled = false
                }
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            cameraProvider?.unbindAll()
            barcodeScanner.close()
            analysisExecutor.shutdown()
        }
    }

    LaunchedEffect(granted, manual) {
        if (!granted || manual) return@LaunchedEffect
        try {
            val provider = suspendCancellableCoroutine { continuation ->
                val future = ProcessCameraProvider.getInstance(context)
                future.addListener(
                    {
                        try {
                            continuation.resume(future.get())
                        } catch (t: Throwable) {
                            continuation.resumeWithException(t)
                        }
                    },
                    ContextCompat.getMainExecutor(context),
                )
            }
            cameraProvider = provider
            val preview = Preview.Builder().build().also {
                it.setSurfaceProvider(previewView.surfaceProvider)
            }
            val analysis = ImageAnalysis.Builder()
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .build()
            analysis.setAnalyzer(
                analysisExecutor,
                MlKitAnalyzer(
                    listOf(barcodeScanner),
                    ImageAnalysis.COORDINATE_SYSTEM_ORIGINAL,
                    ContextCompat.getMainExecutor(context),
                ) { result ->
                    val codes = result.getValue(barcodeScanner)
                    val raw = codes?.firstNotNullOfOrNull { it.rawValue }
                    if (!raw.isNullOrBlank()) acceptPayload(raw)
                },
            )
            provider.unbindAll()
            provider.bindToLifecycle(
                lifecycleOwner,
                CameraSelector.DEFAULT_BACK_CAMERA,
                preview,
                analysis,
            )
            cameraError = null
        } catch (t: Throwable) {
            cameraError = t.message ?: "No se pudo abrir la cámara"
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bg),
    ) {
        CiaccoHeader(
            title = stringResource(R.string.action_scan_qr),
            onBack = onBack,
            actions = {
                CiaccoGhostButton(
                    label = if (manual) {
                        stringResource(R.string.qr_use_camera)
                    } else {
                        stringResource(R.string.qr_manual)
                    },
                    onClick = { manual = !manual },
                    contentColor = bloom.accent,
                )
            },
        )

        if (manual || !granted) {
            ManualPairingPane(
                granted = granted,
                url = manualUrl,
                token = manualToken,
                pairing = pairing,
                onUrlChange = { manualUrl = it },
                onTokenChange = { manualToken = it },
                onRequestPermission = { permissionLauncher.launch(Manifest.permission.CAMERA) },
                onPair = {
                    if (manualUrl.isNotBlank() && !pairing) {
                        pairing = true
                        scope.launch {
                            repository.pair(
                                manualUrl.trim(),
                                manualToken.trim().takeIf(String::isNotBlank),
                            ).onSuccess {
                                SyncScheduler(context).scheduleIfEnabled()
                                onPaired()
                            }.onFailure {
                                repository.notify(it.message ?: "No se pudo emparejar")
                                pairing = false
                            }
                        }
                    }
                },
            )
        } else {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp)
                    .clip(RoundedCornerShape(tokens.radii.xl)),
            ) {
                AndroidView(
                    factory = { previewView },
                    modifier = Modifier.fillMaxSize(),
                )
                Box(
                    Modifier
                        .fillMaxSize()
                        .background(
                            Brush.verticalGradient(
                                listOf(
                                    Color.Black.copy(alpha = 0.42f),
                                    Color.Transparent,
                                    Color.Black.copy(alpha = 0.65f),
                                ),
                            ),
                        ),
                )
                Box(
                    modifier = Modifier
                        .align(Alignment.Center)
                        .size(248.dp)
                        .border(
                            width = 2.dp,
                            color = bloom.accent.copy(alpha = 0.9f),
                            shape = RoundedCornerShape(24.dp),
                        ),
                )
                Column(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth()
                        .navigationBarsPadding()
                        .padding(horizontal = 24.dp, vertical = 28.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    if (pairing) {
                        CircularProgressIndicator(
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(26.dp),
                            color = bloom.accent,
                        )
                        Spacer(Modifier.height(10.dp))
                        Text(
                            text = stringResource(R.string.qr_pairing),
                            style = MaterialTheme.typography.bodyMedium,
                            color = Color.White,
                        )
                    } else {
                        Icon(
                            imageVector = Icons.Rounded.QrCodeScanner,
                            contentDescription = null,
                            tint = Color.White,
                            modifier = Modifier.size(24.dp),
                        )
                        Spacer(Modifier.height(8.dp))
                        Text(
                            text = cameraError ?: stringResource(R.string.qr_scan_hint),
                            style = MaterialTheme.typography.bodyMedium,
                            color = Color.White,
                            textAlign = TextAlign.Center,
                        )
                    }
                }
            }
            Spacer(Modifier.height(16.dp).navigationBarsPadding())
        }
    }
}

@Composable
private fun ManualPairingPane(
    granted: Boolean,
    url: String,
    token: String,
    pairing: Boolean,
    onUrlChange: (String) -> Unit,
    onTokenChange: (String) -> Unit,
    onRequestPermission: () -> Unit,
    onPair: () -> Unit,
) {
    val tokens = CiaccoTheme.tokens

    Column(
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding()
            .padding(horizontal = 20.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        if (!granted) {
            GlassCard(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.CameraAlt,
                        contentDescription = null,
                        tint = tokens.inkSecondary,
                        modifier = Modifier.size(22.dp),
                    )
                    Spacer(Modifier.width(12.dp))
                    Text(
                        text = stringResource(R.string.permission_camera_body),
                        style = MaterialTheme.typography.bodySmall,
                        color = tokens.inkSecondary,
                        modifier = Modifier.weight(1f),
                    )
                }
                Box(Modifier.padding(start = 14.dp, end = 14.dp, bottom = 12.dp)) {
                    CiaccoTonalButton(
                        label = stringResource(R.string.permission_grant),
                        onClick = onRequestPermission,
                    )
                }
            }
        }

        GlassCard(modifier = Modifier.fillMaxWidth()) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = stringResource(R.string.qr_manual_hint),
                    style = MaterialTheme.typography.bodyMedium,
                    color = tokens.inkSecondary,
                )
                OutlinedTextField(
                    value = url,
                    onValueChange = onUrlChange,
                    label = { Text("URL del PC") },
                    placeholder = { Text("ciacco-sync://192.168.1.20:47823?v=5&token=…") },
                    singleLine = true,
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = token,
                    onValueChange = onTokenChange,
                    label = { Text(stringResource(R.string.settings_sync_token)) },
                    singleLine = true,
                    shape = RoundedCornerShape(tokens.radii.md),
                    modifier = Modifier.fillMaxWidth(),
                )
                CiaccoPrimaryButton(
                    label = stringResource(R.string.action_pair),
                    onClick = onPair,
                    enabled = url.isNotBlank() && !pairing,
                    loading = pairing,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        Text(
            text = "El QR del escritorio incluye el token; el modo manual funciona si la cámara no está disponible.",
            style = MaterialTheme.typography.bodySmall,
            color = tokens.inkSecondary,
            modifier = Modifier.padding(horizontal = 4.dp),
        )
    }
}
