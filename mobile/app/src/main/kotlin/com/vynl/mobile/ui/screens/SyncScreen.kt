package com.vynl.mobile.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vynl.mobile.ui.AppViewModel
import com.vynl.mobile.ui.theme.VynlColors
import com.vynl.mobile.ui.theme.VynlFonts
import com.vynl.mobile.ui.theme.VynlRadius

@Composable
fun SyncScreen(viewModel: AppViewModel, onClose: () -> Unit) {
    val syncProgress by viewModel.syncProgress.collectAsStateWithLifecycle()
    val library by viewModel.library.collectAsStateWithLifecycle()
    val downloadedSize by viewModel.downloadedSize.collectAsStateWithLifecycle()
    var pairOpen by remember { mutableStateOf(false) }
    var unpairConfirm by remember { mutableStateOf(false) }
    val paired = viewModel.desktop.paired

    LaunchedEffect(Unit) { viewModel.checkDesktop() }
    BackHandler(enabled = !unpairConfirm) { onClose() }

    if (pairOpen) {
        PairScreen(
            viewModel = viewModel,
            onClose = { pairOpen = false },
            onPaired = {
                pairOpen = false
                viewModel.checkDesktop()
            },
        )
        return
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(VynlColors.bg)
            .statusBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Sync",
                modifier = Modifier
                    .weight(1f)
                    .padding(start = 20.dp),
                color = VynlColors.text,
                fontSize = 21.sp,
                fontWeight = FontWeight.W600,
                letterSpacing = (-0.4).sp,
                fontFamily = VynlFonts.display,
            )
            IconButton(onClick = onClose) {
                Icon(
                    Icons.Rounded.KeyboardArrowDown,
                    contentDescription = "Close sync",
                    tint = VynlColors.dim,
                    modifier = Modifier.size(26.dp),
                )
            }
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(horizontal = 20.dp),
        ) {
            Spacer(Modifier.height(8.dp))
            SyncStatusCard(
                paired = paired,
                online = viewModel.desktopOnline,
                syncing = viewModel.syncing,
                stage = viewModel.syncStage,
                progress = syncProgress,
                onPair = { pairOpen = true },
                onSync = { viewModel.syncLibrary() },
            )
            Spacer(Modifier.height(14.dp))
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(VynlRadius.control))
                    .background(VynlColors.surface)
                    .border(1.dp, VynlColors.line, RoundedCornerShape(VynlRadius.control))
                    .padding(vertical = 15.dp),
            ) {
                SyncStat("SONGS", library.size.toString(), Modifier.weight(1f))
                Box(
                    Modifier
                        .width(1.dp)
                        .height(34.dp)
                        .background(VynlColors.line),
                )
                SyncStat("ON DEVICE", downloadedSize, Modifier.weight(1f))
            }
            Spacer(Modifier.height(14.dp))
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(VynlRadius.control))
                    .background(VynlColors.surface)
                    .border(1.dp, VynlColors.line, RoundedCornerShape(VynlRadius.control))
                    .padding(14.dp),
                verticalAlignment = Alignment.Top,
            ) {
                Icon(
                    Icons.Rounded.Wifi,
                    contentDescription = null,
                    tint = VynlColors.faint,
                    modifier = Modifier
                        .padding(top = 1.dp)
                        .size(15.dp),
                )
                Spacer(Modifier.width(10.dp))
                Text(
                    text = "Keep Vynl open on your desktop and both devices on the same local network (Wi-Fi, Ethernet, etc.). Songs, covers, lyrics and playlists sync directly over your local network.",
                    color = VynlColors.dim,
                    fontSize = 11.5.sp,
                    lineHeight = 18.sp,
                    fontFamily = VynlFonts.display,
                )
            }
            if (paired) {
                Spacer(Modifier.height(22.dp))
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(VynlRadius.control))
                        .clickable { unpairConfirm = true }
                        .padding(vertical = 10.dp),
                    horizontalArrangement = Arrangement.Center,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        Icons.Rounded.DeleteOutline,
                        contentDescription = null,
                        tint = VynlColors.danger,
                        modifier = Modifier.size(15.dp),
                    )
                    Spacer(Modifier.width(7.dp))
                    Text(
                        text = "Forget this desktop",
                        color = VynlColors.danger,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.W600,
                        fontFamily = VynlFonts.display,
                    )
                }
            }
            Spacer(Modifier.height(40.dp))
        }
    }

    if (unpairConfirm) {
        AlertDialog(
            onDismissRequest = { unpairConfirm = false },
            shape = RoundedCornerShape(VynlRadius.control),
            title = {
                Text(
                    text = "Forget this desktop?",
                    color = VynlColors.text,
                    fontFamily = VynlFonts.display,
                    fontWeight = FontWeight.W800,
                )
            },
            text = {
                Text(
                    text = "Sync stops and you will need the QR code to pair again. The library already on this phone stays.",
                    color = VynlColors.dim,
                    fontFamily = VynlFonts.display,
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        unpairConfirm = false
                        viewModel.unpairDesktop()
                    },
                    shape = RoundedCornerShape(VynlRadius.control),
                    colors = ButtonDefaults.buttonColors(containerColor = VynlColors.danger),
                ) {
                    Text(
                        text = "Forget",
                        color = Color.White,
                        fontWeight = FontWeight.W700,
                        fontFamily = VynlFonts.display,
                    )
                }
            },
            dismissButton = {
                TextButton(
                    onClick = { unpairConfirm = false },
                    shape = RoundedCornerShape(VynlRadius.control),
                ) {
                    Text(
                        text = "Cancel",
                        color = VynlColors.dim,
                        fontFamily = VynlFonts.display,
                    )
                }
            },
            containerColor = VynlColors.surface,
        )
    }
}

@Composable
private fun SyncStatusCard(
    paired: Boolean,
    online: Boolean?,
    syncing: Boolean,
    stage: String,
    progress: Float,
    onPair: () -> Unit,
    onSync: () -> Unit,
) {
    val status = when {
        !paired -> "Pair to bring your library over from the desktop."
        syncing -> stage
        online == true -> "Connected on your local network."
        online == false -> "Can't reach the desktop — make sure Vynl is open."
        else -> "Checking the connection"
    }
    val statusColor = when {
        !paired || online == null || syncing -> VynlColors.dim
        online -> VynlColors.success
        else -> VynlColors.danger
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(VynlRadius.control))
            .background(VynlColors.surface)
            .border(1.dp, VynlColors.line, RoundedCornerShape(VynlRadius.control)),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalAlignment = Alignment.Top,
        ) {
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(VynlRadius.control))
                    .background(VynlColors.accent.copy(alpha = 0.12f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    if (paired) Icons.Rounded.Sync else Icons.Rounded.QrCodeScanner,
                    contentDescription = null,
                    tint = VynlColors.accent,
                    modifier = Modifier.size(19.dp),
                )
            }
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = if (paired) "Desktop paired" else "Pair your desktop",
                    color = VynlColors.text,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.W600,
                    fontFamily = VynlFonts.display,
                )
                Spacer(Modifier.height(3.dp))
                Text(
                    text = status,
                    color = statusColor,
                    fontSize = 11.5.sp,
                    lineHeight = 17.sp,
                    fontFamily = VynlFonts.display,
                )
            }
        }

        if (paired && syncing) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 16.dp, bottom = 14.dp),
            ) {
                LinearProgressIndicator(
                    progress = { progress },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(3.dp)
                        .clip(RoundedCornerShape(2.dp)),
                    color = VynlColors.accent,
                    trackColor = VynlColors.bgTop,
                    drawStopIndicator = {},
                )
                Spacer(Modifier.height(7.dp))
                Text(
                    text = "${(progress * 100).toInt()}%",
                    color = VynlColors.faint,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.W600,
                    letterSpacing = 0.6.sp,
                    fontFamily = VynlFonts.mono,
                )
            }
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 16.dp, end = 16.dp, bottom = 16.dp),
        ) {
            SyncAction(
                label = when {
                    !paired -> "Scan pairing code"
                    syncing -> "Syncing"
                    else -> "Sync now"
                },
                icon = if (paired) Icons.Rounded.Sync else Icons.Rounded.QrCodeScanner,
                enabled = !syncing,
                busy = syncing,
                onClick = if (paired) onSync else onPair,
            )
            if (paired) {
                Spacer(Modifier.height(8.dp))
                Text(
                    text = "Scan a new pairing code",
                    modifier = Modifier
                        .align(Alignment.CenterHorizontally)
                        .clip(RoundedCornerShape(VynlRadius.control))
                        .clickable { onPair() }
                        .padding(horizontal = 8.dp, vertical = 5.dp),
                    color = VynlColors.faint,
                    fontSize = 11.5.sp,
                    textAlign = TextAlign.Center,
                    fontFamily = VynlFonts.display,
                )
            }
        }
    }
}

@Composable
private fun SyncAction(
    label: String,
    icon: ImageVector,
    enabled: Boolean,
    busy: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(VynlRadius.control))
            .background(VynlColors.accent.copy(alpha = if (enabled) 0.12f else 0.06f))
            .clickable(enabled = enabled, onClick = onClick)
            .padding(vertical = 11.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (busy) {
            CircularProgressIndicator(
                modifier = Modifier.size(14.dp),
                color = VynlColors.accent,
                strokeWidth = 2.dp,
            )
        } else {
            Icon(
                icon,
                contentDescription = null,
                tint = if (enabled) VynlColors.accent else VynlColors.faint,
                modifier = Modifier.size(16.dp),
            )
        }
        Spacer(Modifier.width(8.dp))
        Text(
            text = label,
            color = if (enabled) VynlColors.accent else VynlColors.faint,
            fontSize = 12.5.sp,
            fontWeight = FontWeight.W700,
            fontFamily = VynlFonts.display,
        )
    }
}

@Composable
private fun SyncStat(label: String, value: String, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = value,
            color = VynlColors.text,
            fontSize = 18.sp,
            fontWeight = FontWeight.W600,
            letterSpacing = (-0.3).sp,
            fontFamily = VynlFonts.display,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = label,
            color = VynlColors.faint,
            fontSize = 9.5.sp,
            fontWeight = FontWeight.W700,
            letterSpacing = 1.2.sp,
            fontFamily = VynlFonts.mono,
        )
    }
}
