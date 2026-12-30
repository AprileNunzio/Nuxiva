package com.nuxiva.edge.features.surface

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

enum class SurfacePlatform(val code: Int) {
    PHONE(0),
    TABLET(1),
    TV(2),
    WALL_PANEL(3),
}

enum class SurfaceListening(val key: String) {
    BACKGROUND("background"),
    FOREGROUND_ONLY("foreground_only"),
    PUSH_TO_TALK("push_to_talk"),
    NONE("none"),
}

enum class SurfaceOverlay(val key: String) {
    WINDOW("window"),
    NOTIFICATION("notification"),
    AMBIENT("ambient"),
    FOREGROUND("foreground"),
}

data class SurfaceProfile(
    val platform: SurfacePlatform,
    val overlay: SurfaceOverlay,
    val listening: SurfaceListening,
    val dpad: Boolean,
    val scopes: List<String>,
    val notes: List<String>,
) {
    companion object {
        private val parser = Json { ignoreUnknownKeys = true }

        fun parse(platform: SurfacePlatform, raw: String): SurfaceProfile? {
            val root = runCatching { parser.parseToJsonElement(raw).jsonObject }.getOrNull() ?: return null
            if (root.containsKey("error")) return null
            val overlay = SurfaceOverlay.entries.firstOrNull { it.key == text(root, "overlay") } ?: return null
            val listening = SurfaceListening.entries.firstOrNull { it.key == text(root, "listening") } ?: return null
            return SurfaceProfile(
                platform = platform,
                overlay = overlay,
                listening = listening,
                dpad = text(root, "input") == "dpad",
                scopes = strings(root, "scopes"),
                notes = strings(root, "notes"),
            )
        }

        private fun text(root: JsonObject, key: String): String? = root[key]?.jsonPrimitive?.contentOrNull

        private fun strings(root: JsonObject, key: String): List<String> =
            (root[key] as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.contentOrNull }
    }
}
