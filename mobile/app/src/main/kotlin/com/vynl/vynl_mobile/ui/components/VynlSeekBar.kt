package com.vynl.vynl_mobile.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.VolumeDown
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.vynl.vynl_mobile.ui.theme.VynlColors
import com.vynl.vynl_mobile.ui.theme.VynlFonts
import com.vynl.vynl_mobile.ui.theme.VynlRadius
import kotlinx.coroutines.delay

@Composable
fun VynlSeekBar(
    positionMs: () -> Long,
    durationMs: () -> Long,
    bufferedMs: () -> Long,
    accent: Color,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    var preview by remember { mutableFloatStateOf(-1f) }
    var dragging by remember { mutableStateOf(false) }
    var position by remember { mutableLongStateOf(positionMs()) }
    var duration by remember { mutableLongStateOf(durationMs()) }
    var bufferedValue by remember { mutableLongStateOf(bufferedMs()) }
    LaunchedEffect(Unit) {
        while (true) {
            if (!dragging) {
                position = positionMs()
                duration = durationMs()
                bufferedValue = bufferedMs()
            }
            delay(200)
        }
    }
    val total = duration.coerceAtLeast(1L)
    val live = (position.toFloat() / total.toFloat()).coerceIn(0f, 1f)
    val progress = if (preview >= 0f) preview else live
    val shown = if (preview >= 0f) (preview * total).toLong() else position
    val buffered = (bufferedValue.toFloat() / total.toFloat()).coerceIn(0f, 1f)

    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = formatClock(shown),
            modifier = Modifier.width(42.dp),
            color = VynlColors.dim,
            fontSize = 12.sp,
            fontFamily = VynlFonts.display,
            fontWeight = FontWeight.W500,
        )
        Canvas(
            modifier = Modifier
                .weight(1f)
                .height(30.dp)
                .pointerInput(total) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        dragging = true
                        preview = (down.position.x / size.width).coerceIn(0f, 1f)
                        var last = down.position.x
                        var moved = false
                        while (true) {
                            val event = awaitPointerEvent()
                            val change = event.changes.firstOrNull() ?: break
                            if (!change.pressed) {
                                val fraction = (last / size.width).coerceIn(0f, 1f)
                                val target = (fraction * total).toLong()
                                position = target
                                onSeek(target)
                                dragging = false
                                preview = -1f
                                change.consume()
                                break
                            }
                            val dx = kotlin.math.abs(change.position.x - down.position.x)
                            val dy = kotlin.math.abs(change.position.y - down.position.y)
                            if (moved || dx > dy) {
                                moved = true
                                last = change.position.x
                                preview = (last / size.width).coerceIn(0f, 1f)
                                change.consume()
                            }
                        }
                    }
                },
        ) {
            drawSlider(progress, dragging, accent, buffered = buffered)
        }
        Text(
            text = formatClock(duration),
            modifier = Modifier
                .width(42.dp)
                .padding(start = 11.dp),
            color = VynlColors.dim,
            fontSize = 12.sp,
            fontFamily = VynlFonts.display,
            fontWeight = FontWeight.W500,
        )
    }
}

@Composable
fun VynlVolumeBar(
    volume: Int,
    accent: Color,
    onVolumeChange: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    var preview by remember { mutableFloatStateOf(-1f) }
    var dragging by remember { mutableStateOf(false) }
    val live = (volume.coerceIn(0, 100) / 100f).coerceIn(0f, 1f)
    val progress = if (preview >= 0f) preview else live

    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            Icons.Rounded.VolumeDown,
            contentDescription = null,
            tint = VynlColors.dim,
            modifier = Modifier.height(30.dp).padding(end = 12.dp).size(20.dp),
        )
        Canvas(
            modifier = Modifier
                .weight(1f)
                .height(30.dp)
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        dragging = true
                        preview = (down.position.x / size.width).coerceIn(0f, 1f)
                        var last = down.position.x
                        while (true) {
                            val event = awaitPointerEvent()
                            val change = event.changes.firstOrNull() ?: break
                            if (!change.pressed) {
                                val fraction = (last / size.width).coerceIn(0f, 1f)
                                onVolumeChange((fraction * 100).toInt().coerceIn(0, 100))
                                dragging = false
                                preview = -1f
                                change.consume()
                                break
                            }
                            last = change.position.x
                            preview = (last / size.width).coerceIn(0f, 1f)
                            change.consume()
                        }
                    }
                },
        ) {
            drawSlider(progress, dragging, accent)
        }

        Spacer(Modifier.width(53.dp))
    }
}

private fun DrawScope.drawSlider(
    progress: Float,
    dragging: Boolean,
    accent: Color,
    buffered: Float? = null,
) {
    val trackHeight = 3.dp.toPx()
    val top = (size.height - trackHeight) / 2f
    val radius = CornerRadius(VynlRadius.control.toPx())

    drawRoundRect(
        color = VynlColors.text.copy(alpha = 0.20f),
        topLeft = Offset(0f, top),
        size = Size(size.width, trackHeight),
        cornerRadius = radius,
    )
    if (buffered != null && buffered > 0f) {
        drawRoundRect(
            color = VynlColors.text.copy(alpha = 0.34f),
            topLeft = Offset(0f, top),
            size = Size(size.width * buffered, trackHeight),
            cornerRadius = radius,
        )
    }
    if (progress > 0f) {
        drawRoundRect(
            color = accent,
            topLeft = Offset(0f, top),
            size = Size(size.width * progress, trackHeight),
            cornerRadius = radius,
        )
    }

    val side = if (dragging) 13.dp.toPx() else 9.dp.toPx()
    val center = Offset(size.width * progress, size.height / 2f)
    val glowSide = side + 10.dp.toPx()
    rotate(degrees = 45f, pivot = center) {
        drawRoundRect(
            color = accent.copy(alpha = if (dragging) 0.34f else 0.2f),
            topLeft = Offset(center.x - glowSide / 2f, center.y - glowSide / 2f),
            size = Size(glowSide, glowSide),
            cornerRadius = CornerRadius(3.dp.toPx()),
        )
        drawRoundRect(
            color = accent,
            topLeft = Offset(center.x - side / 2f, center.y - side / 2f),
            size = Size(side, side),
            cornerRadius = CornerRadius(2.dp.toPx()),
        )
    }
}

internal fun formatClock(milliseconds: Long): String {
    val total = (milliseconds / 1000).coerceAtLeast(0)
    val hours = total / 3600
    val minutes = (total / 60) % 60
    val seconds = total % 60
    return if (hours > 0) {
        "$hours:${minutes.toString().padStart(2, '0')}:${seconds.toString().padStart(2, '0')}"
    } else {
        "$minutes:${seconds.toString().padStart(2, '0')}"
    }
}
