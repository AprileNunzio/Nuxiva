package com.nuxiva.edge.features.live_session

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.nuxiva.edge.R
import com.nuxiva.logic.live.LivePhase
import com.nuxiva.logic.live.LiveSessionState

@Composable
fun LiveControlsBar(
    state: LiveSessionState,
    onToggleMute: () -> Unit,
    onToggleCamera: () -> Unit,
    onTogglePause: () -> Unit,
    onEnd: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FilledTonalButton(
            onClick = onToggleMute,
            modifier = Modifier.heightIn(min = 48.dp),
        ) {
            Text(stringResource(if (state.muted) R.string.live_btn_unmute else R.string.live_btn_mute))
        }
        FilledTonalButton(
            onClick = onToggleCamera,
            modifier = Modifier.heightIn(min = 48.dp),
        ) {
            Text(stringResource(R.string.live_btn_camera))
        }
        FilledTonalButton(
            onClick = onTogglePause,
            modifier = Modifier.heightIn(min = 48.dp),
        ) {
            Text(stringResource(if (state.phase == LivePhase.PAUSED) R.string.live_btn_resume else R.string.live_btn_pause))
        }
        Button(
            onClick = onEnd,
            colors = ButtonDefaults.buttonColors(containerColor = Color(0xFFBE123C), contentColor = Color.White),
            modifier = Modifier.heightIn(min = 48.dp),
        ) {
            Text(stringResource(R.string.live_btn_end))
        }
    }
}
