package com.vynl.vynl_mobile.ui.components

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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import coil3.compose.AsyncImage
import com.vynl.vynl_mobile.ui.AppViewModel
import com.vynl.vynl_mobile.ui.theme.VynlColors
import com.vynl.vynl_mobile.ui.theme.VynlFonts
import com.vynl.vynl_mobile.ui.theme.VynlRadius
import java.net.URLEncoder

internal fun blobatarUrl(seed: String, size: Int): String {
    val safe = URLEncoder.encode(seed.trim().ifBlank { "vynl" }, "UTF-8").replace("+", "%20")
    return "https://blobatar.dev/avatar/$safe?size=$size&background=none&gen=2"
}

@Composable
internal fun AccountAvatar(seed: String, size: Dp, modifier: Modifier = Modifier) {
    Box(modifier = modifier.size(size)) {
        AsyncImage(
            model = blobatarUrl(seed, size = (size.value * 4).toInt().coerceAtLeast(96)),
            contentDescription = "Profile avatar",
            modifier = Modifier.fillMaxSize().clip(CircleShape),
        )
    }
}

@Composable
internal fun AccountMenu(
    expanded: Boolean,
    onDismiss: () -> Unit,
    displayName: String,
    onAccount: () -> Unit,
    onSettings: () -> Unit,
) {
    DropdownMenu(
        expanded = expanded,
        onDismissRequest = onDismiss,
        containerColor = VynlColors.surface,
        shape = RoundedCornerShape(VynlRadius.control),
        tonalElevation = 0.dp,
        shadowElevation = 16.dp,
    ) {
        Column(modifier = Modifier.widthIn(min = 220.dp, max = 240.dp).padding(vertical = 4.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                AccountAvatar(seed = displayName.ifBlank { "vynl" }, size = 34.dp)
                Column(modifier = Modifier.weight(1f)) {
                    Text(displayName, color = VynlColors.text, fontSize = 14.sp, fontWeight = FontWeight.W600, fontFamily = VynlFonts.display, maxLines = 1)
                    Text("Profile", color = VynlColors.faint, fontSize = 10.sp, fontFamily = VynlFonts.mono, maxLines = 1)
                }
            }
            HorizontalDivider(color = VynlColors.line)
            AccountMenuItem("Profile", Icons.Rounded.Person) { onDismiss(); onAccount() }
            AccountMenuItem("Settings", Icons.Rounded.Tune) { onDismiss(); onSettings() }
        }
    }
}

@Composable
private fun AccountMenuItem(label: String, icon: androidx.compose.ui.graphics.vector.ImageVector, onClick: () -> Unit) {
    DropdownMenuItem(
        modifier = Modifier.height(44.dp),
        text = { Text(label, color = VynlColors.dim, fontSize = 12.5.sp, fontWeight = FontWeight.W500, fontFamily = VynlFonts.display) },
        leadingIcon = { Icon(icon, contentDescription = null, tint = VynlColors.dim, modifier = Modifier.size(16.dp)) },
        onClick = onClick,
        colors = androidx.compose.material3.MenuDefaults.itemColors(textColor = VynlColors.dim, leadingIconColor = VynlColors.dim),
    )
}

@Composable
internal fun AccountDialog(viewModel: AppViewModel, onDismiss: () -> Unit) {
    val seed = viewModel.displayName.ifBlank { viewModel.nickname }
    Dialog(onDismissRequest = onDismiss) {
        Surface(
            modifier = Modifier.fillMaxWidth(0.92f).padding(vertical = 24.dp),
            shape = RoundedCornerShape(VynlRadius.control),
            color = VynlColors.surface,
            border = androidx.compose.foundation.BorderStroke(1.dp, VynlColors.line),
        ) {
            Column(modifier = Modifier.padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("VYNL", modifier = Modifier.weight(1f), color = VynlColors.faint, fontSize = 9.5.sp, fontFamily = VynlFonts.mono, letterSpacing = 1.8.sp)
                    Box(modifier = Modifier.size(36.dp), contentAlignment = Alignment.Center) {
                        Box(
                            modifier = Modifier.size(24.dp).clip(RoundedCornerShape(VynlRadius.control))
                                .background(VynlColors.surfaceRaised)
                                .border(1.dp, VynlColors.line, RoundedCornerShape(VynlRadius.control))
                                .clickable { onDismiss() }.rotate(45f),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(Icons.Rounded.Close, contentDescription = "Close", tint = VynlColors.faint, modifier = Modifier.rotate(-45f).size(12.dp))
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(VynlRadius.control)).background(VynlColors.bg).padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    AccountAvatar(seed = seed, size = 46.dp)
                    Column(modifier = Modifier.weight(1f)) {
                        Text("PROFILE", color = VynlColors.faint, fontSize = 9.5.sp, fontFamily = VynlFonts.mono, letterSpacing = 1.6.sp)
                        Text(seed, color = VynlColors.text, fontSize = 14.sp, fontWeight = FontWeight.W600, fontFamily = VynlFonts.display, maxLines = 1)
                        Text("Keep everything on this device.", color = VynlColors.faint, fontSize = 10.5.sp, lineHeight = 15.sp, fontFamily = VynlFonts.display)
                    }
                }

                OutlinedTextField(
                    value = viewModel.displayName,
                    onValueChange = { viewModel.saveDisplayName(it) },
                    label = { Text("Nickname", color = VynlColors.faint) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedTextColor = VynlColors.text,
                        unfocusedTextColor = VynlColors.text,
                        focusedBorderColor = VynlColors.accent,
                        unfocusedBorderColor = VynlColors.line,
                        cursorColor = VynlColors.accent,
                    ),
                )
                Text("Your name across Vynl. Leave blank for a random nickname.", color = VynlColors.faint, fontSize = 10.5.sp, lineHeight = 15.sp, fontFamily = VynlFonts.display)
            }
        }
    }
}
