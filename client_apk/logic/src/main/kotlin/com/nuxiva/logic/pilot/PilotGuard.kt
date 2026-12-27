package com.nuxiva.logic.pilot

data class UiNodeSpec(
    val nodeId: String,
    val label: String,
    val clickable: Boolean,
    val isPassword: Boolean,
)

enum class PilotKillState {
    IDLE,
    ACTIVE,
    HALTED_BY_USER,
    HALTED_BY_SECURITY,
}

sealed interface PilotPlanOutcome {
    data class ClickNode(val nodeId: String, val sanitizedLabel: String) : PilotPlanOutcome
    data class RequestVisionCrop(val nodeId: String) : PilotPlanOutcome
    data class Blocked(val reason: String) : PilotPlanOutcome
}

object PilotGuard {
    private val deniedPackages = listOf(
        "keepass",
        "1password",
        "bitwarden",
        "lastpass",
        "paypal",
        "revolut",
        "banking",
        "wallet",
        "authenticator",
        "com.android.vending",
    )

    private val secretPrefixes = listOf("sk-", "nvapi-", "ghp_", "gho_", "AIza", "eyJ")

    fun isSensitivePackage(packageName: String, title: String): Boolean {
        val pkg = packageName.lowercase()
        val ttl = title.lowercase()
        return deniedPackages.any { pkg.contains(it) || ttl.contains(it) }
    }

    fun scrubPii(input: String): String {
        return input.split(' ').joinToString(" ") { token ->
            val clean = token.trim(',', '.', ';', ':', '"', '\'', '(', ')', '[', ']')
            when {
                secretPrefixes.any { clean.startsWith(it) } && clean.length >= 16 -> "[REDACTED_KEY]"
                (clean.length == 6 || clean.length == 8) && clean.all { it.isDigit() } -> "[REDACTED_OTP]"
                else -> token
            }
        }
    }

    fun planClick(
        state: PilotKillState,
        packageName: String,
        windowTitle: String,
        focusedIsPassword: Boolean,
        nodes: List<UiNodeSpec>,
        query: String,
    ): PilotPlanOutcome {
        if (state != PilotKillState.ACTIVE) {
            return PilotPlanOutcome.Blocked("kill_switch_active")
        }
        if (focusedIsPassword) {
            return PilotPlanOutcome.Blocked("password_field_blocked")
        }
        if (isSensitivePackage(packageName, windowTitle)) {
            return PilotPlanOutcome.Blocked("sensitive_app_blocked")
        }
        val needle = query.trim().lowercase()
        if (needle.isEmpty()) {
            return PilotPlanOutcome.Blocked("empty_target_query")
        }

        var unlabeled: UiNodeSpec? = null
        for (node in nodes) {
            if (node.isPassword || !node.clickable) continue
            val clean = scrubPii(node.label)
            if (clean.lowercase().contains(needle)) {
                return PilotPlanOutcome.ClickNode(node.nodeId, clean)
            }
            if (clean.isBlank() && unlabeled == null) {
                unlabeled = node
            }
        }

        return if (unlabeled != null) {
            PilotPlanOutcome.RequestVisionCrop(unlabeled.nodeId)
        } else {
            PilotPlanOutcome.Blocked("target_node_not_found")
        }
    }
}
