package com.nuxiva.logic.live

public enum class LivePhase {
    IDLE,
    LISTENING,
    THINKING,
    SPEAKING,
    PAUSED,
    MUTED,
}

public sealed interface LiveWidget {
    public val id: String

    public data class TimerWidget(
        public override val id: String,
        public val label: String,
        public val remainingSeconds: Int,
    ) : LiveWidget

    public data class PilotActionWidget(
        public override val id: String,
        public val appLabel: String,
        public val actionSummary: String,
        public val requiresConfirm: Boolean,
    ) : LiveWidget

    public data class MetricWidget(
        public override val id: String,
        public val title: String,
        public val value: String,
    ) : LiveWidget

    public data class AlertWidget(
        public override val id: String,
        public val source: String,
        public val message: String,
        public val urgent: Boolean,
    ) : LiveWidget
}

public data class LiveSessionState(
    public val phase: LivePhase = LivePhase.IDLE,
    public val muted: Boolean = false,
    public val cameraActive: Boolean = false,
    public val caption: String = "",
    public val widgets: List<LiveWidget> = emptyList(),
)

public object LiveSessionReducer {
    public fun start(state: LiveSessionState): LiveSessionState {
        return state.copy(
            phase = if (state.muted) LivePhase.MUTED else LivePhase.LISTENING,
        )
    }

    public fun toggleMute(state: LiveSessionState): LiveSessionState {
        val nextMuted = !state.muted
        val nextPhase = when {
            nextMuted -> LivePhase.MUTED
            state.phase == LivePhase.MUTED -> LivePhase.LISTENING
            else -> state.phase
        }
        return state.copy(muted = nextMuted, phase = nextPhase)
    }

    public fun togglePause(state: LiveSessionState): LiveSessionState {
        val nextPhase = if (state.phase == LivePhase.PAUSED) {
            if (state.muted) LivePhase.MUTED else LivePhase.LISTENING
        } else {
            LivePhase.PAUSED
        }
        return state.copy(phase = nextPhase)
    }

    public fun toggleCamera(state: LiveSessionState): LiveSessionState {
        return state.copy(cameraActive = !state.cameraActive)
    }

    public fun onBargeIn(state: LiveSessionState): LiveSessionState {
        if (state.phase == LivePhase.SPEAKING || state.phase == LivePhase.THINKING) {
            return state.copy(phase = if (state.muted) LivePhase.MUTED else LivePhase.LISTENING)
        }
        return state
    }

    public fun onUserUtterance(state: LiveSessionState, transcript: String): LiveSessionState {
        val clean = transcript.trim()
        if (clean.isEmpty()) return state
        return state.copy(phase = LivePhase.THINKING, caption = clean)
    }

    public fun onAssistantReply(
        state: LiveSessionState,
        replyText: String,
        widget: LiveWidget? = null,
    ): LiveSessionState {
        val updatedWidgets = if (widget != null) {
            state.widgets.filterNot { it.id == widget.id } + widget
        } else {
            state.widgets
        }
        return state.copy(
            phase = LivePhase.SPEAKING,
            caption = replyText.trim(),
            widgets = updatedWidgets,
        )
    }

    public fun dismissWidget(state: LiveSessionState, widgetId: String): LiveSessionState {
        return state.copy(widgets = state.widgets.filterNot { it.id == widgetId })
    }

    public fun end(state: LiveSessionState): LiveSessionState {
        return LiveSessionState(phase = LivePhase.IDLE, cameraActive = false, widgets = state.widgets)
    }
}
