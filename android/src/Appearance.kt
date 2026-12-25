package io.github.bitmvk.weathernot

import android.content.Context
import android.content.res.Configuration
import android.os.Build

internal object Appearance {
    init {
        System.loadLibrary("weather_not")
    }

    private val PALETTES = listOf("accent1", "accent2", "accent3", "neutral1", "neutral2")
    private val TONES_FROM_THE_LIGHTEST = listOf(0, 10, 50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 1000)

    private external fun tellTheApp(isDark: Boolean, tones: IntArray)

    fun tellTheApp(context: Context) = tellTheApp(isDark(context), tones(context))

    fun isDark(context: Context): Boolean =
        context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES

    fun tones(context: Context): IntArray {
        val androidHasThem = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
        if (!androidHasThem) return IntArray(0)
        val names = PALETTES.flatMap { palette -> TONES_FROM_THE_LIGHTEST.map { "system_${palette}_$it" } }
        return names.map { context.getColor(context.resources.getIdentifier(it, "color", "android")) }.toIntArray()
    }
}
