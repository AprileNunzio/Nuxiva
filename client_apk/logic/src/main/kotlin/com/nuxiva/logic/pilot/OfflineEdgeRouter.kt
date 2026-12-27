package com.nuxiva.logic.pilot

sealed interface OfflineAction {
    data class SetTimer(val minutes: Int) : OfflineAction
    data class SetAlarm(val label: String) : OfflineAction
    data class ToggleFlashlight(val enabled: Boolean) : OfflineAction
    data class OpenApp(val appName: String) : OfflineAction
    data object RequiresServerBrain : OfflineAction
}

object OfflineEdgeRouter {
    fun route(rawUtterance: String): OfflineAction {
        val text = rawUtterance.trim().lowercase()
        if (text.isEmpty()) return OfflineAction.RequiresServerBrain

        if (text.contains("torcia on") || text.contains("flashlight on")) {
            return OfflineAction.ToggleFlashlight(true)
        }
        if (text.contains("torcia off") || text.contains("flashlight off")) {
            return OfflineAction.ToggleFlashlight(false)
        }
        if (text.startsWith("timer ")) {
            val mins = text.removePrefix("timer ").filter { it.isDigit() }.toIntOrNull()
            if (mins != null && mins in 1..720) {
                return OfflineAction.SetTimer(mins)
            }
        }
        if (text.startsWith("sveglia ") || text.startsWith("alarm ")) {
            val label = text.substringAfter(' ').trim()
            if (label.isNotEmpty()) {
                return OfflineAction.SetAlarm(label)
            }
        }
        if (text.startsWith("apri ") || text.startsWith("open ")) {
            val target = text.substringAfter(' ').trim()
            if (target.isNotEmpty() && !PilotGuard.isSensitivePackage(target, target)) {
                return OfflineAction.OpenApp(target)
            }
        }
        return OfflineAction.RequiresServerBrain
    }
}
