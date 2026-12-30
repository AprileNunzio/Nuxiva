package com.nuxiva.edge.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.nuxiva.edge.R
import com.nuxiva.edge.features.surface.SurfaceListening
import com.nuxiva.edge.features.surface.SurfacePlatform
import com.nuxiva.edge.features.surface.SurfaceProbe

private fun listeningLabel(listening: SurfaceListening): Int = when (listening) {
    SurfaceListening.BACKGROUND -> R.string.surface_listening_background
    SurfaceListening.FOREGROUND_ONLY -> R.string.surface_listening_foreground
    SurfaceListening.PUSH_TO_TALK -> R.string.surface_listening_ptt
    SurfaceListening.NONE -> R.string.surface_listening_none
}

private fun platformLabel(platform: SurfacePlatform): Int = when (platform) {
    SurfacePlatform.PHONE -> R.string.surface_platform_phone
    SurfacePlatform.TABLET -> R.string.surface_platform_tablet
    SurfacePlatform.TV -> R.string.surface_platform_tv
    SurfacePlatform.WALL_PANEL -> R.string.surface_platform_wall
}

@Composable
fun SurfaceCard() {
    val context = LocalContext.current
    val tokens = LocalTokens.current
    val profile = remember { SurfaceProbe(context).resolve() } ?: return
    InfoCard(stringResource(R.string.surface_title)) {
        Column {
            Text(
                stringResource(R.string.surface_platform_title) + ": " + stringResource(platformLabel(profile.platform)),
                style = MaterialTheme.typography.bodySmall,
                color = tokens.muted,
            )
            Text(
                stringResource(listeningLabel(profile.listening)),
                style = MaterialTheme.typography.titleSmall,
                color = tokens.accent,
            )
        }
    }
}
