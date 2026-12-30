package com.nuxiva.edge.features.surface

object NativeSurface {

    private val loaded: Boolean = try {
        System.loadLibrary("nuxiva_surface")
        true
    } catch (_: UnsatisfiedLinkError) {
        false
    }

    val isAvailable: Boolean
        get() = loaded

    external fun resolve(platform: Int, mask: Int): String
}
