package com.nuxiva.logic.pilot

import kotlin.test.Test
import kotlin.test.assertEquals

class OfflineEdgeRouterTest {
    @Test
    fun routesOfflineCommandsAndBlocksSensitiveApps() {
        assertEquals(OfflineAction.ToggleFlashlight(true), OfflineEdgeRouter.route("Torcia on"))
        assertEquals(OfflineAction.SetTimer(15), OfflineEdgeRouter.route("Timer 15 minuti"))
        assertEquals(OfflineAction.OpenApp("spotify"), OfflineEdgeRouter.route("Apri Spotify"))
        assertEquals(OfflineAction.RequiresServerBrain, OfflineEdgeRouter.route("Apri Revolut"))
    }
}
