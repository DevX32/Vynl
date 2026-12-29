package com.vynl.mobile.ui.screens

import android.Manifest
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ExperimentalGetImage
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.NoPhotography
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.vynl.mobile.ui.AppViewModel
import com.vynl.mobile.ui.theme.VynlColors
import com.vynl.mobile.ui.theme.VynlFonts
import com.vynl.mobile.ui.theme.VynlRadius
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.common.InputImage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.guava.await
import androidx.compose.ui.text.font.FontWeight
import kotlinx.coroutines.launch
import kotlin.coroutines.resume
import kotlin.coroutines.suspendCoroutine

private val teardownScope = kotlinx.coroutines.CoroutineScope(
    Dispatchers.IO + SupervisorJob(),
)

data class PairingPayload(
    val host: String,
    val pin: String,
    val alts: List<String> = emptyList(),
    val fp: String = "",
)

fun isLanHost(value: String): Boolean {
    if (value.contains('@') || value.contains('/')) return false
    val stripped = value.removePrefix("http://").removePrefix("https://").substringBefore('/').trim()
    if (stripped.contains('@')) return false
    val host = when {
        stripped.startsWith("[") -> stripped.substringAfter('[').substringBefore(']').trim()
        stripped.count { it == ':' } > 1 -> stripped 
        else -> stripped.substringBefore(':').trim()
    }
    if (host.isEmpty()) return false
    if (
        host.equals("localhost", ignoreCase = true) ||
        host.equals("ip6-localhost", ignoreCase = true) ||
        host.equals("ip6-loopback", ignoreCase = true)
    ) {
        return true
    }
    val v6 = host.lowercase()
    if (v6 == "::1") return true
    if (v6.startsWith("fe8") || v6.startsWith("fe9") || v6.startsWith("fea") || v6.startsWith("feb")) return true
    if (v6.startsWith("fc") || v6.startsWith("fd")) return true
    if (host.matches(Regex("^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$"))) return true
    if (host.endsWith(".local", ignoreCase = true)) {
        val name = host.dropLast(6)
        if (name.matches(Regex("^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$"))) return true
    }

    val parts = host.split('.')
    if (parts.size != 4) return false
    val nums = parts.map { it.toIntOrNull() ?: return false }
    if (nums.any { it !in 0..255 }) return false
    return nums[0] == 10 ||
        (nums[0] == 172 && nums[1] in 16..31) ||
        (nums[0] == 192 && nums[1] == 168) ||
        (nums[0] == 169 && nums[1] == 254) ||
        nums[0] == 127
}

fun parsePairingPayload(raw: String): PairingPayload? {
    val uri = runCatching { Uri.parse(raw.trim()) }.getOrNull() ?: return null
    if (!"vynl".equals(uri.scheme, ignoreCase = true)) return null
    if (!"pair".equals(uri.host, ignoreCase = true)) return null

    val host = uri.getQueryParameter("h")?.trim().orEmpty()
    val pin = uri.getQueryParameter("pin")?.trim().orEmpty()
    if (host.isEmpty() || pin.isEmpty()) return null
    if (!host.matches(Regex("^[A-Za-z0-9.:\\-\\[\\]]+$"))) return null
    if (!host.all { it != '/' && it != '?' && it != '#' && it != '@' }) return null
    if (!isLanHost(host)) return null

    val port = uri.getQueryParameter("p")?.trim().orEmpty()
    if (port.isNotEmpty()) {
        val parsed = port.toIntOrNull()
        if (parsed == null || parsed !in 1..65535 || !port.matches(Regex("^[0-9]{1,5}$"))) {
            return null
        }
    }
    val fp = uri.getQueryParameter("fp")?.trim().orEmpty().lowercase()
    if (fp.isNotEmpty() && !fp.matches(Regex("^[0-9a-f]{64}$"))) return null

    fun withPort(value: String): String {
        val cleaned = value.trim().removePrefix("http://").removePrefix("https://").removeSuffix("/")
        if (cleaned.isEmpty()) return cleaned
        if (Regex(""":\d+$""").containsMatchIn(cleaned)) return cleaned
        return if (port.isEmpty()) cleaned else "$cleaned:$port"
    }

    val alts = (uri.getQueryParameter("a") ?: "")
        .take(2048)
        .split(',')
        .map { it.trim() }
        .filter { it.isNotEmpty() && isLanHost(it) }
        .take(8)
        .map(::withPort)

    return PairingPayload(host = withPort(host), pin = pin, alts = alts, fp = fp)
}

@OptIn(ExperimentalGetImage::class)
@Composable
fun PairScreen(
    viewModel: AppViewModel,
    onClose: () -> Unit,
    onPaired: () -> Unit,
) {
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var viewfinderReady by remember { mutableStateOf(false) }
    var cameraGranted by remember { mutableStateOf(false) }
    var permissionRequested by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val activity = context as? android.app.Activity
    val cameraPermanentlyDenied = permissionRequested
        && ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) != android.content.pm.PackageManager.PERMISSION_GRANTED
        && !(activity?.shouldShowRequestPermissionRationale(Manifest.permission.CAMERA) ?: false)

    BackHandler { onClose() }

    val requestPermission = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        cameraGranted = granted
        permissionRequested = true
        if (!granted) {
            val rationale = (context as? android.app.Activity)
                ?.shouldShowRequestPermissionRationale(Manifest.permission.CAMERA) ?: false
            error = if (rationale) "Vynl needs the camera to read the pairing code."
            else "Vynl can't use the camera — enable it in Settings to scan a code."
        }
    }

    LaunchedEffect(Unit) {
        if (!cameraGranted && !permissionRequested) {
            requestPermission.launch(Manifest.permission.CAMERA)
        }
    }

    val cameraProviderFuture = remember {
        runCatching { ProcessCameraProvider.getInstance(context) }.getOrNull()
    }
    val preview = remember {
        runCatching {
            Preview.Builder()
                .setResolutionSelector(
                    ResolutionSelector.Builder()
                        .build(),
                )
                .build()
        }.getOrNull()
    }
    val analyzer = remember {
        runCatching {
            ImageAnalysis.Builder()
                .setTargetResolution(android.util.Size(1280, 720))
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .build()
        }.getOrNull()
    }
    val executor = remember { ContextCompat.getMainExecutor(context) }
    var scanned by remember { mutableStateOf(false) }

    val scanner = remember {
        runCatching {
            com.google.mlkit.vision.barcode.BarcodeScanning.getClient(
                com.google.mlkit.vision.barcode.BarcodeScannerOptions.Builder()
                    .setBarcodeFormats(com.google.mlkit.vision.barcode.common.Barcode.FORMAT_QR_CODE)
                    .build(),
            )
        }.getOrNull()
    }

    LaunchedEffect(Unit) {
        if (scanner == null) {
            error = "The scanner couldn't start on this phone."
        }
    }

    LaunchedEffect(cameraGranted, cameraProviderFuture, preview, analyzer) {
        if (!cameraGranted) return@LaunchedEffect
        val boundPreview = preview ?: run {
            error = "Camera didn't open."
            return@LaunchedEffect
        }
        val boundAnalyzer = analyzer ?: run {
            error = "Camera didn't open."
            return@LaunchedEffect
        }
        val future = cameraProviderFuture ?: run {
            error = "Camera didn't open."
            return@LaunchedEffect
        }
        runCatching {
            val provider = future.await()
            provider.unbindAll()
            provider.bindToLifecycle(
                lifecycleOwner,
                CameraSelector.DEFAULT_BACK_CAMERA,
                boundPreview,
                boundAnalyzer,
            )
            viewfinderReady = true
        }.onFailure {
            error = "Camera didn't open."
        }
    }

    DisposableEffect(analyzer) {
        analyzer?.let { activeAnalyzer ->
            activeAnalyzer.setAnalyzer(executor) { image ->
                try {
                    if (!scanned) {
                        val mediaImage = image.image
                        if (mediaImage == null) {
                            image.close()
                            return@setAnalyzer
                        }
                        val activeScanner = scanner ?: run {
                            image.close()
                            error = "The scanner couldn't start on this phone."
                            return@setAnalyzer
                        }
                        val inputImage = com.google.mlkit.vision.common.InputImage.fromMediaImage(
                            mediaImage,
                            image.imageInfo.rotationDegrees,
                        )
                        activeScanner.process(inputImage)
                            .addOnSuccessListener { barcodes ->
                                for (barcode in barcodes) {
                                    val text = barcode.rawValue ?: continue
                                    if (text.isBlank()) continue
                                    val payload = parsePairingPayload(text)
                                    if (payload == null) {
                                        error = "That isn't a Vynl pairing code."
                                        continue
                                    }
                                    if (scanned) return@addOnSuccessListener
                                    scanned = true
                                    if (!busy) {
                                        busy = true
                                        scope.launch(Dispatchers.IO) {
                                            val failure = runCatching {
                                                viewModel.pairDesktop(
                                                    address = payload.host,
                                                    pin = payload.pin,
                                                    alts = payload.alts,
                                                    fingerprint = payload.fp,
                                                    autoSync = true,
                                                )
                                            }.getOrElse { "Pairing failed." }
                                            busy = false
                                            if (failure == null) {
                                                onPaired()
                                            } else {
                                                error = failure
                                                scanned = false
                                            }
                                        }
                                    }
                                    break
                                }
                                image.close()
                            }
                            .addOnFailureListener {
                                image.close()
                            }
                    } else {
                        image.close()
                    }
                } catch (e: Throwable) {
                    runCatching { image.close() }
                    error = "The scanner hit a problem."
                }
            }
        }
        onDispose {
            analyzer?.clearAnalyzer()
            scanner?.close()
            teardownScope.launch {
                runCatching { cameraProviderFuture?.await()?.unbindAll() }
            }
        }
    }

    Box(
        modifier = Modifier.fillMaxSize().background(VynlColors.bg),
    ) {
        if (cameraGranted) {
            AndroidView(
                factory = { ctx ->
                    PreviewView(ctx).apply {
                        scaleType = PreviewView.ScaleType.FILL_CENTER
                        runCatching { preview?.setSurfaceProvider(this.surfaceProvider) }
                    }
                },
                modifier = Modifier.fillMaxSize(),
            )
            ScannerOverlay()
            if (!viewfinderReady && error == null && !busy) {
                CircularProgressIndicator(
                    color = VynlColors.accent,
                    strokeWidth = 2.2.dp,
                    modifier = Modifier
                        .align(Alignment.Center)
                        .size(32.dp),
                )
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 34.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = androidx.compose.foundation.layout.Arrangement.Center,
            ) {
                Icon(
                    Icons.Rounded.NoPhotography,
                    contentDescription = null,
                    tint = VynlColors.faint,
                    modifier = Modifier.size(34.dp),
                )
                Spacer(Modifier.height(18.dp))
                Text(
                    text = "Camera access needed",
                    color = VynlColors.text,
                    fontSize = 19.sp,
                    fontWeight = FontWeight.W700,
                    letterSpacing = (-0.3).sp,
                    fontFamily = VynlFonts.display,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    text = error ?: "Vynl needs the camera to read the pairing code.",
                    color = VynlColors.dim,
                    fontSize = 13.5.sp,
                    lineHeight = 21.sp,
                    textAlign = TextAlign.Center,
                    fontFamily = VynlFonts.display,
                )
                Spacer(Modifier.height(20.dp))
                androidx.compose.material3.OutlinedButton(
                    onClick = {
                        if (cameraPermanentlyDenied) {
                            val intent = android.content.Intent(
                                android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                android.net.Uri.fromParts("package", context.packageName, null),
                            )
                            context.startActivity(intent)
                        } else {
                            error = null
                            permissionRequested = false
                            requestPermission.launch(Manifest.permission.CAMERA)
                        }
                    },
                    shape = RoundedCornerShape(VynlRadius.control),
                    border = androidx.compose.foundation.BorderStroke(1.dp, VynlColors.lineStrong),
                ) {
                    Text(
                        text = if (cameraPermanentlyDenied) "Open app settings" else "Try again",
                        color = VynlColors.text,
                        fontFamily = VynlFonts.display,
                    )
                }
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(
                    Brush.verticalGradient(
                        listOf(Color.Black.copy(alpha = 0.45f), Color.Transparent),
                    ),
                )
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onClose) {
                Icon(
                    Icons.Rounded.KeyboardArrowDown,
                    contentDescription = "Back to sync",
                    tint = VynlColors.text,
                    modifier = Modifier.size(30.dp),
                )
            }
            Text(
                text = "Pair desktop",
                modifier = Modifier.weight(1f),
                textAlign = TextAlign.Center,
                color = VynlColors.text,
                fontSize = 16.sp,
                fontWeight = FontWeight.W700,
                fontFamily = VynlFonts.display,
            )
            Spacer(Modifier.width(48.dp))
        }

        val statusTitle = when {
            busy -> "Pairing with your desktop"
            error != null -> "Couldn't pair"
            else -> "Scan the pairing code"
        }
        val statusTone = when {
            busy -> VynlColors.accent
            error != null -> VynlColors.danger
            else -> VynlColors.text
        }
        val statusBody = when {
            busy -> "Checking the certificate, then your library starts syncing."
            error != null -> error as String
            else -> "In Vynl desktop, open Settings → Mobile Sync and point the camera at the QR code."
        }

        Box(
            modifier = Modifier
                .fillMaxSize()
                .navigationBarsPadding()
                .padding(horizontal = 20.dp, vertical = 20.dp),
            contentAlignment = Alignment.BottomCenter,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(VynlRadius.hero))
                    .background(VynlColors.surface.copy(alpha = 0.96f))
                    .border(1.dp, VynlColors.lineStrong, RoundedCornerShape(VynlRadius.hero))
                    .padding(16.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(statusTone),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = statusTitle,
                        modifier = Modifier.weight(1f),
                        color = statusTone,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.W700,
                        letterSpacing = 0.2.sp,
                        fontFamily = VynlFonts.display,
                    )
                    if (busy) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(15.dp),
                            color = VynlColors.accent,
                            strokeWidth = 2.dp,
                        )
                    }
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    text = statusBody,
                    color = VynlColors.dim,
                    fontSize = 12.5.sp,
                    lineHeight = 19.sp,
                    fontFamily = VynlFonts.display,
                )
                if (error != null && !busy) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = "Keep scanning — a valid code will pair automatically.",
                        color = VynlColors.faint,
                        fontSize = 11.sp,
                        lineHeight = 16.sp,
                        fontFamily = VynlFonts.display,
                    )
                }
            }
        }
    }
}

@Composable
private fun ScannerOverlay() {
    val transition = rememberInfiniteTransition(label = "scanner")
    val line by transition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(2400, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "scanner-line",
    )
    Canvas(Modifier.fillMaxSize()) {
        val hole = size.minDimension * 0.7f
        val left = (size.width - hole) / 2f
        val top = size.height * 0.44f - hole / 2f
        val corner = 14.dp.toPx()

        val scrim = Path().apply {
            fillType = PathFillType.EvenOdd
            addRect(Rect(0f, 0f, size.width, size.height))
            addRoundRect(RoundRect(left, top, left + hole, top + hole, corner, corner))
        }
        drawPath(scrim, Color.Black.copy(alpha = 0.56f))

        val arm = 26.dp.toPx()
        val stroke = 2.5.dp.toPx()
        fun bracket(from: Offset, end: Offset) {
            drawLine(
                color = VynlColors.accent,
                start = from,
                end = end,
                strokeWidth = stroke,
                cap = StrokeCap.Round,
            )
        }
        val right = left + hole
        val bottom = top + hole
        bracket(Offset(left, top), Offset(left + arm, top))
        bracket(Offset(left, top), Offset(left, top + arm))
        bracket(Offset(right, top), Offset(right - arm, top))
        bracket(Offset(right, top), Offset(right, top + arm))
        bracket(Offset(left, bottom), Offset(left + arm, bottom))
        bracket(Offset(left, bottom), Offset(left, bottom - arm))
        bracket(Offset(right, bottom), Offset(right - arm, bottom))
        bracket(Offset(right, bottom), Offset(right, bottom - arm))

        val scanY = top + 12.dp.toPx() + (hole - 24.dp.toPx()) * line
        drawLine(
            color = VynlColors.accent.copy(alpha = 0.8f),
            start = Offset(left + 16.dp.toPx(), scanY),
            end = Offset(left + hole - 16.dp.toPx(), scanY),
            strokeWidth = 1.5.dp.toPx(),
            cap = StrokeCap.Round,
        )
    }
}
