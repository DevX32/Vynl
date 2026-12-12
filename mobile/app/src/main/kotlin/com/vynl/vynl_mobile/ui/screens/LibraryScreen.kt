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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vynl.vynl_mobile.data.LocalTrack
import com.vynl.vynl_mobile.ui.AppViewModel
import com.vynl.vynl_mobile.ui.components.EmptyState
import com.vynl.vynl_mobile.ui.components.LocalTrackAction
import com.vynl.vynl_mobile.ui.components.LocalTrackActionsSheet
import com.vynl.vynl_mobile.ui.components.SectionHeader
import com.vynl.vynl_mobile.ui.components.TrackTile
import com.vynl.vynl_mobile.ui.theme.VynlColors
import com.vynl.vynl_mobile.ui.theme.VynlFonts
import com.vynl.vynl_mobile.ui.theme.VynlRadius

@Composable
fun LibraryScreen(viewModel: AppViewModel) {
    val library by viewModel.library.collectAsStateWithLifecycle()
    val playback by viewModel.player.state.collectAsStateWithLifecycle()
    var query by remember { mutableStateOf("") }
    var actionsFor by remember { mutableStateOf<LocalTrack?>(null) }
    var confirmRemove by remember { mutableStateOf<LocalTrack?>(null) }

    val needle = query.trim().lowercase()
    val tracks = library.filter { track ->
        needle.isEmpty() ||
            track.title.lowercase().contains(needle) ||
            track.artist.lowercase().contains(needle) ||
            track.album.orEmpty().lowercase().contains(needle)
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 2.dp, bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(androidx.compose.foundation.shape.RoundedCornerShape(1.dp))
                    .background(VynlColors.accent),
            )
            Spacer(Modifier.size(8.dp))
            Text(
                text = "YOUR LIBRARY",
                color = VynlColors.faint,
                fontSize = 10.sp,
                fontWeight = FontWeight.W800,
                letterSpacing = 1.8.sp,
                fontFamily = VynlFonts.display,
            )
            if (library.isNotEmpty()) {
                Text(
                    text = "  ·  ${library.size}",
                    color = VynlColors.faint.copy(alpha = 0.7f),
                    fontSize = 10.sp,
                    fontWeight = FontWeight.W700,
                    letterSpacing = 1.sp,
                    fontFamily = VynlFonts.display,
                )
            }
        }
        OutlinedTextField(
            value = query,
            onValueChange = { query = it },
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 16.dp, end = 16.dp, bottom = 6.dp),
            singleLine = true,
            textStyle = androidx.compose.ui.text.TextStyle(
                fontSize = 14.sp,
                color = VynlColors.text,
                fontFamily = VynlFonts.display,
            ),
            placeholder = {
                Text(
                    "Search songs, artists, albums",
                    color = VynlColors.faint,
                    fontSize = 14.sp,
                    fontFamily = VynlFonts.display,
                )
            },
            leadingIcon = {
                Icon(
                    Icons.Rounded.Search,
                    contentDescription = null,
                    tint = VynlColors.faint,
                    modifier = Modifier.size(20.dp),
                )
            },
            shape = RoundedCornerShape(VynlRadius.control),
            colors = OutlinedTextFieldDefaults.colors(
                focusedContainerColor = VynlColors.surfaceRaised,
                unfocusedContainerColor = VynlColors.surfaceRaised,
                focusedBorderColor = VynlColors.lineStrong,
                unfocusedBorderColor = VynlColors.line,
                cursorColor = VynlColors.accent,
                focusedTextColor = VynlColors.text,
                unfocusedTextColor = VynlColors.text,
            ),
        )

        if (library.isEmpty()) {
            EmptyState(
                icon = Icons.Rounded.LibraryMusic,
                title = "Library",
                subtitle = "Songs you download land here, and they play without a connection.",
                modifier = Modifier.fillMaxSize(),
            )
            return@Column
        }

        SectionHeader(
            title = if (needle.isEmpty()) "TRACKS" else "RESULTS",
            trailing = if (needle.isEmpty() && tracks.isNotEmpty()) {
                {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .padding(start = 10.dp)
                            .clickable { viewModel.playLocalShuffled(tracks) },
                    ) {
                        Icon(
                            Icons.Rounded.Shuffle,
                            contentDescription = null,
                            tint = VynlColors.accent,
                            modifier = Modifier.size(16.dp),
                        )
                        Spacer(Modifier.size(6.dp))
                        Text(
                            text = "Shuffle all",
                            color = VynlColors.accent,
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.W700,
                            fontFamily = VynlFonts.display,
                        )
                    }
                }
            } else {
                null
            },
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = androidx.compose.foundation.layout.PaddingValues(bottom = 30.dp),
        ) {
            items(tracks, key = { it.id }) { track ->
                TrackTile(
                    track = track.toCatalogue(),
                    coverPath = track.coverPath,
                    active = playback.track?.id == track.id,
                    subtitle = track.album,
                    onTap = {
                        val index = tracks.indexOf(track)
                        viewModel.playLocal(tracks, index)
                    },
                    onMore = { actionsFor = track },
                )
            }
        }

        val menuTrack = actionsFor
        if (menuTrack != null) {
            LocalTrackActionsSheet(
                track = menuTrack.toCatalogue(),
                actions = listOf(
                    LocalTrackAction(
                        icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
                        title = "Add to playlist",
                        onClick = { viewModel.openPlaylistPicker(menuTrack.toCatalogue()) },
                    ),
                    LocalTrackAction(
                        icon = Icons.Rounded.Delete,
                        title = "Remove from library",
                        destructive = true,
                        onClick = { confirmRemove = menuTrack },
                    ),
                ),
                onDismiss = { actionsFor = null },
            )
        }

        val pendingRemove = confirmRemove
        if (pendingRemove != null) {
            AlertDialog(
                onDismissRequest = { confirmRemove = null },
                shape = RoundedCornerShape(VynlRadius.control),
                title = {
                    Text(
                        text = "Remove from library?",
                        color = VynlColors.text,
                        fontFamily = VynlFonts.display,
                        fontWeight = FontWeight.W800,
                    )
                },
                text = {
                    Text(
                        text = "“${pendingRemove.title}” will be deleted from this phone and removed from your playlists. You can re-download it anytime.",
                        color = VynlColors.dim,
                        fontFamily = VynlFonts.display,
                    )
                },
                confirmButton = {
                    Button(
                        onClick = {
                            viewModel.removeFromLibrary(pendingRemove)
                            confirmRemove = null
                        },
                        shape = RoundedCornerShape(VynlRadius.control),
                        colors = ButtonDefaults.buttonColors(containerColor = VynlColors.danger),
                    ) {
                        Text(
                            text = "Remove",
                            color = Color.White,
                            fontWeight = FontWeight.W700,
                            fontFamily = VynlFonts.display,
                        )
                    }
                },
                dismissButton = {
                    TextButton(
                        onClick = { confirmRemove = null },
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
}
