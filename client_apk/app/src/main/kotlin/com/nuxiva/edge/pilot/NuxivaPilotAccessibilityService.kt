package com.nuxiva.edge.pilot

import android.accessibilityservice.AccessibilityService
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import com.nuxiva.logic.pilot.PilotGuard
import com.nuxiva.logic.pilot.PilotKillState
import com.nuxiva.logic.pilot.PilotPlanOutcome
import com.nuxiva.logic.pilot.UiNodeSpec

class NuxivaPilotAccessibilityService : AccessibilityService() {
    @Volatile
    private var state: PilotKillState = PilotKillState.IDLE

    private val screenOffReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == Intent.ACTION_SCREEN_OFF) {
                state = PilotKillState.HALTED_BY_SECURITY
            }
        }
    }

    override fun onServiceConnected() {
        super.onServiceConnected()
        registerReceiver(screenOffReceiver, IntentFilter(Intent.ACTION_SCREEN_OFF))
    }

    override fun onDestroy() {
        unregisterReceiver(screenOffReceiver)
        super.onDestroy()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        val pkg = event?.packageName?.toString().orEmpty()
        if (PilotGuard.isSensitivePackage(pkg, "")) {
            state = PilotKillState.HALTED_BY_SECURITY
        }
    }

    override fun onInterrupt() {
        state = PilotKillState.HALTED_BY_USER
    }

    fun haltByUser() {
        state = PilotKillState.HALTED_BY_USER
    }

    fun activate() {
        state = PilotKillState.ACTIVE
    }

    fun executeTargetQuery(query: String): PilotPlanOutcome {
        val root = rootInActiveWindow ?: return PilotPlanOutcome.Blocked("no_active_window")
        val pkg = root.packageName?.toString().orEmpty()
        val focusedPassword = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.isPassword == true
        val specs = mutableListOf<UiNodeSpec>()
        collectNodes(root, specs, 0)
        val outcome = PilotGuard.planClick(state, pkg, "", focusedPassword, specs, query)
        if (outcome is PilotPlanOutcome.ClickNode) {
            performClickById(root, outcome.nodeId)
        }
        return outcome
    }

    private fun collectNodes(node: AccessibilityNodeInfo, out: MutableList<UiNodeSpec>, depth: Int) {
        if (depth > 8 || out.size >= 128) return
        val id = node.viewIdResourceName ?: "${depth}_${out.size}"
        val label = node.text?.toString() ?: node.contentDescription?.toString().orEmpty()
        out.add(UiNodeSpec(id, label, node.isClickable, node.isPassword))
        for (i in 0 until node.childCount) {
            val child = node.getChild(i) ?: continue
            collectNodes(child, out, depth + 1)
        }
    }

    private fun performClickById(node: AccessibilityNodeInfo, targetId: String): Boolean {
        if (node.viewIdResourceName == targetId && node.isClickable) {
            return node.performAction(AccessibilityNodeInfo.ACTION_CLICK)
        }
        for (i in 0 until node.childCount) {
            val child = node.getChild(i) ?: continue
            if (performClickById(child, targetId)) return true
        }
        return false
    }
}
