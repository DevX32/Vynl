package com.vynl.vynl_mobile.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.vynl.vynl_mobile.R
import com.vynl.vynl_mobile.ui.theme.VynlColors
import com.vynl.vynl_mobile.ui.theme.VynlFonts
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

@Composable
fun SplashScreen(onExited: () -> Unit) {
    val enterEasing = CubicBezierEasing(0.16f, 1f, 0.3f, 1f)
    val exitEasing = CubicBezierEasing(0.4f, 0f, 0.2f, 1f)
    val alpha = remember { Animatable(0f) }
    val scale = remember { Animatable(0.5f) }
    val turn = remember { Animatable(-10f) }
    val textAlpha = remember { Animatable(0f) }
    val textRise = remember { Animatable(10f) }
    val exit = remember { Animatable(0f) }
    var exiting by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        launch { alpha.animateTo(1f, tween(900, delayMillis = 120, easing = enterEasing)) }
        launch { scale.animateTo(1f, tween(900, delayMillis = 120, easing = enterEasing)) }
        launch { turn.animateTo(0f, tween(900, delayMillis = 120, easing = enterEasing)) }
        launch { textAlpha.animateTo(1f, tween(700, delayMillis = 700, easing = enterEasing)) }
        launch { textRise.animateTo(0f, tween(700, delayMillis = 700, easing = enterEasing)) }
        delay(1_520)
        exiting = true
        exit.animateTo(1f, tween(400, easing = exitEasing))
        onExited()
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(VynlColors.bg),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Image(
            painter = painterResource(R.mipmap.ic_launcher_foreground),
            contentDescription = "Vynl",
            contentScale = ContentScale.Fit,
            modifier = Modifier
                .size(160.dp)
                .graphicsLayer {
                    this.alpha = alpha.value * (1f - exit.value)
                    val grow = 1f + 0.05f * exit.value
                    scaleX = scale.value * grow
                    scaleY = scale.value * grow
                    rotationZ = turn.value
                },
        )
        Text(
            text = "VYNL",
            color = VynlColors.text.copy(alpha = 0.72f),
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 10.sp,
            fontFamily = VynlFonts.display,
            modifier = Modifier.graphicsLayer {
                this.alpha = textAlpha.value * (1f - exit.value)
                translationY = textRise.value
            },
        )
    }
}
