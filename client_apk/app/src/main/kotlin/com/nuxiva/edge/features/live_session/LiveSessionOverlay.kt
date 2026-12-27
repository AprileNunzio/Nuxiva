package com.nuxiva.edge.features.live_session

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.nuxiva.edge.R
import com.nuxiva.edge.hub.CoreOrb
import com.nuxiva.logic.live.LivePhase
import com.nuxiva.logic.live.LiveSessionReducer
import com.nuxiva.logic.live.LiveSessionState
import kotlin.math.min

@Composable
fun LiveSessionOverlay(
    audioLevel: Float,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var state by remember { mutableStateOf(LiveSessionReducer.start(LiveSessionState())) }

    LaunchedEffect(Unit) {
        state = LiveSessionReducer.start(state)
    }

    val phaseColor = when (state.phase) {
        LivePhase.LISTENING -> Color(0xFF22D3EE)
        LivePhase.THINKING -> Color(0xFFF59E0B)
        LivePhase.SPEAKING -> Color(0xFF10B981)
        LivePhase.PAUSED -> Color(0xFF64748B)
        LivePhase.MUTED -> Color(0xFFF43F5E)
        LivePhase.IDLE -> Color(0xFF38BDF8)
    }

    val phaseLabel = stringResource(
        when (state.phase) {
            LivePhase.IDLE -> R.string.live_phase_idle
            LivePhase.LISTENING -> R.string.live_phase_listening
            LivePhase.THINKING -> R.string.live_phase_thinking
            LivePhase.SPEAKING -> R.string.live_phase_speaking
            LivePhase.PAUSED -> R.string.live_phase_paused
            LivePhase.MUTED -> R.string.live_phase_muted
        },
    )

    BoxWithConstraints(
        modifier = modifier
            .fillMaxSize()
            .background(Brush.verticalGradient(listOf(Color(0xFF030712), Color(0xFF0A192F))))
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(horizontal = 20.dp, vertical = 16.dp),
    ) {
        val orbSize = min(maxWidth.value * 0.68f, maxHeight.value * 0.36f).dp
        Column(
            modifier = Modifier.fillMaxSize(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = stringResource(R.string.live_barge_in_hint),
                style = MaterialTheme.typography.labelMedium,
                color = Color(0xFF94A3B8),
                textAlign = TextAlign.Center,
            )

            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                CoreOrb(
                    tone = phaseColor,
                    level = if (state.muted || state.phase == LivePhase.PAUSED) 0f else audioLevel,
                    size = orbSize,
                    title = stringResource(R.string.live_mode_toggle),
                    detail = phaseLabel,
                    modifier = Modifier.clickable { state = LiveSessionReducer.onBargeIn(state) },
                )
                if (state.caption.isNotEmpty()) {
                    Text(
                        text = state.caption,
                        style = MaterialTheme.typography.bodyLarge,
                        color = Color.White,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp),
                    )
                }
            }

            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                AnimatedVisibility(
                    visible = state.widgets.isNotEmpty(),
                    enter = fadeIn() + slideInVertically { it / 2 },
                    exit = fadeOut() + slideOutVertically { it / 2 },
                ) {
                    LiveWidgetSheet(
                        widgets = state.widgets,
                        onApprovePilot = { id -> state = LiveSessionReducer.dismissWidget(state, id) },
                        onDismiss = { id -> state = LiveSessionReducer.dismissWidget(state, id) },
                    )
                }

                LiveControlsBar(
                    state = state,
                    onToggleMute = { state = LiveSessionReducer.toggleMute(state) },
                    onToggleCamera = { state = LiveSessionReducer.toggleCamera(state) },
                    onTogglePause = { state = LiveSessionReducer.togglePause(state) },
                    onEnd = {
                        state = LiveSessionReducer.end(state)
                        onClose()
                    },
                )
            }
        }
    }
}
