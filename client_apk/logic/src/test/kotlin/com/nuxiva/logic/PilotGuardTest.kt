package com.nuxiva.logic.pilot

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class PilotGuardTest {
    @Test
    fun blocksBankingAndPasswordFocus() {
        val banking = PilotGuard.planClick(
            PilotKillState.ACTIVE,
            "com.revolut.app",
            "Wallet",
            false,
            emptyList(),
            "send",
        )
        assertEquals(PilotPlanOutcome.Blocked("sensitive_app_blocked"), banking)

        val password = PilotGuard.planClick(
            PilotKillState.ACTIVE,
            "com.example.app",
            "Login",
            true,
            emptyList(),
            "submit",
        )
        assertEquals(PilotPlanOutcome.Blocked("password_field_blocked"), password)
    }

    @Test
    fun scrubsOtpAndSelectsAccessibilityNode() {
        val outcome = PilotGuard.planClick(
            PilotKillState.ACTIVE,
            "com.example.notes",
            "Notes",
            false,
            listOf(UiNodeSpec("id_save", "Save 918273", clickable = true, isPassword = false)),
            "save",
        )
        assertTrue(outcome is PilotPlanOutcome.ClickNode)
        assertEquals("id_save", outcome.nodeId)
        assertTrue(!outcome.sanitizedLabel.contains("918273"))
    }
}
