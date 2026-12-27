package com.nuxiva.logic.pilot

public data class UiNodeSpec(
    public val nodeId: String,
    public val label: String,
    public val clickable: Boolean,
    public val isPassword: Boolean,
)

public enum class PilotKillState {
    IDLE,
    ACTIVE,
    HALTED_BY_USER,
    HALTED_BY_SECURITY,
}

public sealed interface PilotPlanOutcome {
    public data class ClickNode(public val nodeId: String, public val sanitizedLabel: String) : PilotPlanOutcome
    public data class RequestVisionCrop(public val nodeId: String) : PilotPlanOutcome
    public data class Blocked(public val reason: String) : PilotPlanOutcome
}

public object PilotGuard {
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

    public fun isSensitivePackage(packageName: String, title: String): Boolean {
        val pkg = packageName.lowercase()
        val ttl = title.lowercase()
        return deniedPackages.any { pkg.contains(it) || ttl.contains(it) }
    }

    public fun scrubPii(input: String): String {
        return input.split(' ').joinToString(" ") { token ->
            val clean = token.trim(',', '.', ';', ':', '"', '\'', '(', ')', '[', ']')
            when {
                secretPrefixes.any { clean.startsWith(it) } && clean.length >= 16 -> "[REDACTED_KEY]"
                (clean.length == 6 || clean.length == 8) && clean.all { it.isDigit() } -> "[REDACTED_OTP]"
                else -> token
            }
        }
    }

    public fun planClick(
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
