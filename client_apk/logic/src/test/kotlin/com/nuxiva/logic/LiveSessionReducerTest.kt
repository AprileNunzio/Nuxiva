package com.nuxiva.logic.live

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class LiveSessionReducerTest {
    @Test
    fun bargeInInterruptsSpeakingToListening() {
        var state = LiveSessionReducer.start(LiveSessionState())
        state = LiveSessionReducer.onUserUtterance(state, "Imposta un timer di 5 minuti")
        assertEquals(LivePhase.THINKING, state.phase)

        val timer = LiveWidget.TimerWidget("t1", "Timer", 300)
        state = LiveSessionReducer.onAssistantReply(state, "Timer avviato", timer)
        assertEquals(LivePhase.SPEAKING, state.phase)
        assertEquals(1, state.widgets.size)

        state = LiveSessionReducer.onBargeIn(state)
        assertEquals(LivePhase.LISTENING, state.phase)

        state = LiveSessionReducer.dismissWidget(state, "t1")
        assertTrue(state.widgets.isEmpty())
    }
}
