package io.ciacco.app.ui

import android.Manifest
import android.content.Context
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CameraAlt
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import org.json.JSONObject
import java.util.concurrent.Executors
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

@Composable
fun QrScannerScreen(onBack: () -> Unit, onPaired: () -> Unit) {
    val context = LocalContext.current
    val repository = LocalRepository.current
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

    LaunchedEffect(granted) {
        if (!granted) return@LaunchedEffect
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

    Column(Modifier.fillMaxSize()) {
        CiaccoTopBar(
            title = stringResource(R.string.action_scan_qr),
            onBack = onBack,
            actions = {
                TextButton(onClick = { manual = !manual }) {
                    Text(
                        if (manual) stringResource(R.string.qr_use_camera)
                        else stringResource(R.string.qr_manual),
                    )
                }
            },
        )
        if (manual || !granted) {
            ManualPairing(
                granted = granted,
                url = manualUrl,
                token = manualToken,
                pairing = pairing,
                onUrlChange = { manualUrl = it },
                onTokenChange = { manualToken = it },
                onRequestPermission = {
                    permissionLauncher.launch(Manifest.permission.CAMERA)
                },
                onPair = {
                    if (manualUrl.isNotBlank() && !pairing) {
                        pairing = true
                        scope.launch {
                            repository.pair(manualUrl.trim(), manualToken.trim().takeIf(String::isNotBlank))
                                .onSuccess {
                                    SyncScheduler(context).scheduleIfEnabled()
                                    onPaired()
                                }
                                .onFailure {
                                    repository.notify(it.message ?: "No se pudo emparejar")
                                    pairing = false
                                }
                        }
                    }
                },
            )
        } else {
            Box(Modifier.fillMaxSize()) {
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
                                    Color.Black.copy(alpha = 0.35f),
                                    Color.Transparent,
                                    Color.Black.copy(alpha = 0.45f),
                                ),
                            ),
                        ),
                )
                Box(
                    modifier = Modifier
                        .align(Alignment.Center)
                        .size(246.dp)
                        .border(
                            width = 1.dp,
                            color = MaterialTheme.colorScheme.primary,
                            shape = RoundedCornerShape(12.dp),
                        ),
                )
                Column(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth()
                        .padding(horizontal = 28.dp, vertical = 40.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    if (pairing) {
                        CircularProgressIndicator(
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(26.dp),
                            color = MaterialTheme.colorScheme.primary,
                        )
                        Spacer(Modifier.height(10.dp))
                        Text(
                            text = stringResource(R.string.qr_pairing),
                            style = MaterialTheme.typography.bodyMedium,
                            color = Color.White,
                        )
                    } else {
                        Icon(
                            Icons.Rounded.QrCodeScanner,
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
        }
    }
}

@Composable
private fun ManualPairing(
    granted: Boolean,
    url: String,
    token: String,
    pairing: Boolean,
    onUrlChange: (String) -> Unit,
    onTokenChange: (String) -> Unit,
    onRequestPermission: () -> Unit,
    onPair: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 18.dp),
        verticalArrangement = Arrangement.Top,
    ) {
        if (!granted) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    Icons.Rounded.CameraAlt,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(Modifier.size(10.dp))
                Text(
                    text = stringResource(R.string.permission_camera_body),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            TextButton(onClick = onRequestPermission) {
                Text(stringResource(R.string.permission_grant))
            }
            Spacer(Modifier.height(8.dp))
        }
        Text(
            text = stringResource(R.string.qr_manual_hint),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(14.dp))
        OutlinedTextField(
            value = url,
            onValueChange = onUrlChange,
            label = { Text("URL del PC") },
            placeholder = { Text("ciacco-sync://192.168.1.20:47823?v=5&token=…") },
            singleLine = true,
            shape = RoundedCornerShape(6.dp),
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = token,
            onValueChange = onTokenChange,
            label = { Text(stringResource(R.string.settings_sync_token)) },
            singleLine = true,
            shape = RoundedCornerShape(6.dp),
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(14.dp))
        Button(
            onClick = onPair,
            enabled = url.isNotBlank() && !pairing,
            shape = RoundedCornerShape(6.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            if (pairing) {
                CircularProgressIndicator(
                    strokeWidth = 2.dp,
                    modifier = Modifier.size(18.dp),
                    color = MaterialTheme.colorScheme.onPrimary,
                )
                Spacer(Modifier.size(8.dp))
            }
            Text(stringResource(R.string.action_pair))
        }
        Spacer(Modifier.height(12.dp))
        Text(
            text = "El QR del escritorio incluye el token; el código manual sirve si la cámara no está disponible.",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

private fun parsePairingPayload(raw: String): Pair<String, String?>? {
    val trimmed = raw.trim()
    if (trimmed.isEmpty()) return null
    if (trimmed.startsWith("{")) {
        val root = runCatching { JSONObject(trimmed) }.getOrNull() ?: return null
        val url = root.optString("pairingUrl").ifBlank { root.optString("url") }
        if (url.isBlank()) return null
        val token = root.optString("token").takeIf(String::isNotBlank)
        return url to token
    }
    if (trimmed.startsWith("http://", ignoreCase = true) ||
        trimmed.startsWith("https://", ignoreCase = true) ||
        trimmed.startsWith("ciacco-sync://", ignoreCase = true)
    ) {
        return trimmed to null
    }
    return null
}
