package com.vynl.vynl_mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vynl.vynl_mobile.ui.AppViewModel
import com.vynl.vynl_mobile.ui.components.EmptyState
import com.vynl.vynl_mobile.ui.components.SectionHeader
import com.vynl.vynl_mobile.ui.components.ArtTile
import com.vynl.vynl_mobile.ui.theme.VynlColors
import com.vynl.vynl_mobile.ui.theme.VynlFonts
import com.vynl.vynl_mobile.ui.theme.VynlRadius
import androidx.compose.ui.graphics.Brush

@Composable
fun PlaylistsScreen(viewModel: AppViewModel) {
    androidx.compose.runtime.LaunchedEffect(Unit) { viewModel.refreshStore() }
    val playlists by viewModel.playlists.collectAsStateWithLifecycle()
    val covers by viewModel.playlistCovers.collectAsStateWithLifecycle()

    if (playlists.isEmpty()) {
        EmptyState(
            icon = Icons.Rounded.QueueMusic,
            title = "Playlists",
            subtitle = "Make a playlist and the songs you add to it live here.",
            modifier = Modifier.fillMaxSize(),
        )
        return
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = androidx.compose.foundation.layout.PaddingValues(bottom = 30.dp),
    ) {
        item {
            Row(
                modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 2.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(6.dp)
                        .clip(RoundedCornerShape(1.dp))
                        .background(VynlColors.accent),
                )
                Spacer(Modifier.width(8.dp))
                Text(
                    text = "YOUR PLAYLISTS",
                    color = VynlColors.faint,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.W800,
                    letterSpacing = 1.8.sp,
                    fontFamily = VynlFonts.display,
                )
                Text(
                    text = "  ·  ${playlists.size}",
                    color = VynlColors.faint.copy(alpha = 0.7f),
                    fontSize = 10.sp,
                    fontWeight = FontWeight.W700,
                    letterSpacing = 1.sp,
                    fontFamily = VynlFonts.display,
                )
            }
        }
        items(playlists, key = { it.id }) { playlist ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(VynlRadius.tile))
                    .clickable { viewModel.openLocalPlaylist(playlist.id) }
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val (localCover, remoteCover) = covers[playlist.id] ?: Pair(null, null)
                if (localCover != null || remoteCover != null) {
                    ArtTile(
                        coverUrl = remoteCover,
                        coverPath = localCover,
                        size = 60.dp,
                        radius = VynlRadius.control,
                    )
                } else {
                    Box(
                        modifier = Modifier
                            .size(60.dp)
                            .clip(RoundedCornerShape(VynlRadius.control))
                            .background(
                                Brush.linearGradient(
                                    listOf(
                                        VynlColors.accent.copy(alpha = 0.26f),
                                        VynlColors.accent.copy(alpha = 0.08f),
                                    ),
                                ),
                            ),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            if (playlist.id == "liked") {
                                Icons.Rounded.Favorite
                            } else {
                                Icons.Rounded.QueueMusic
                            },
                            contentDescription = null,
                            tint = VynlColors.accent,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                }
                Spacer(Modifier.width(14.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = playlist.name,
                        maxLines = 1,
                        color = VynlColors.text,
                        fontSize = 14.5.sp,
                        fontWeight = FontWeight.W700,
                        fontFamily = VynlFonts.display,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = if (playlist.trackCount == 1) "1 track" else "${playlist.trackCount} tracks",
                        color = VynlColors.faint,
                        fontSize = 11.5.sp,
                        fontFamily = VynlFonts.display,
                    )
                }
                Icon(
                    Icons.Rounded.ChevronRight,
                    contentDescription = null,
                    tint = VynlColors.faint.copy(alpha = 0.7f),
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}
