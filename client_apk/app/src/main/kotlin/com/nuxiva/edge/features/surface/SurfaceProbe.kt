package com.nuxiva.edge.features.surface

import android.Manifest
import android.app.UiModeManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.os.BatteryManager
import android.os.PowerManager
import android.provider.Settings

class SurfaceProbe(private val context: Context) {

    fun platform(): SurfacePlatform {
        val modes = context.getSystemService(Context.UI_MODE_SERVICE) as? UiModeManager
        if (modes?.currentModeType == Configuration.UI_MODE_TYPE_TELEVISION) return SurfacePlatform.TV
        val smallest = context.resources.configuration.smallestScreenWidthDp
        return if (smallest >= TABLET_DP) SurfacePlatform.TABLET else SurfacePlatform.PHONE
    }

    fun mask(platform: SurfacePlatform): Int {
        var mask = 0
        if (Settings.canDrawOverlays(context)) mask = mask or OVERLAY_WINDOW
        if (granted(Manifest.permission.RECORD_AUDIO)) mask = mask or MICROPHONE
        if (granted(Manifest.permission.FOREGROUND_SERVICE_MICROPHONE)) mask = mask or FOREGROUND_SERVICE
        if (platform == SurfacePlatform.TV && context.packageManager.hasSystemFeature(PackageManager.FEATURE_MICROPHONE)) {
            mask = mask or REMOTE_MIC
        }
        if (screenOn()) mask = mask or SCREEN_ON
        if (batteryOk()) mask = mask or BATTERY_OK
        return mask
    }

    fun resolve(): SurfaceProfile? {
        if (!NativeSurface.isAvailable) return null
        val platform = platform()
        return SurfaceProfile.parse(platform, NativeSurface.resolve(platform.code, mask(platform)))
    }

    private fun granted(permission: String): Boolean =
        context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    private fun screenOn(): Boolean =
        (context.getSystemService(Context.POWER_SERVICE) as? PowerManager)?.isInteractive == true

    private fun batteryOk(): Boolean {
        val status = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)) ?: return true
        val plugged = status.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0
        val level = status.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = status.getIntExtra(BatteryManager.EXTRA_SCALE, -1)
        if (plugged || level < 0 || scale <= 0) return true
        return level * PERCENT / scale >= MIN_BATTERY_PERCENT
    }

    private companion object {
        const val TABLET_DP = 600
        const val PERCENT = 100
        const val MIN_BATTERY_PERCENT = 20
        const val OVERLAY_WINDOW = 1
        const val MICROPHONE = 1 shl 1
        const val FOREGROUND_SERVICE = 1 shl 2
        const val REMOTE_MIC = 1 shl 3
        const val SCREEN_ON = 1 shl 4
        const val BATTERY_OK = 1 shl 5
    }
}
