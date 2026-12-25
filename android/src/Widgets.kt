package io.github.bitmvk.weathernot

import android.app.PendingIntent
import android.app.WallpaperColors
import android.app.WallpaperManager
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.SizeF
import android.widget.RemoteViews
import java.nio.ByteBuffer
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sqrt
import org.json.JSONArray
import org.json.JSONObject

/**
 * Puts the forecast on the home screen: a picture that Rust draws, with invisible parts over it that
 * can be tapped, as Android does not say where on a picture a tap was. The Rust half is
 * `src/home_screen.rs`. It works while the app is closed.
 */
internal object Widgets {
    init {
        System.loadLibrary("weather_not")
    }

    /** What a launcher that says nothing about sizes gets, in dp. */
    private val USUAL = SizeF(360f, 180f)

    /**
     * How much of a screen all the pictures of one widget may take together. Android refuses more
     * than one and a half.
     */
    private const val SHARE = 1.2f

    /** Drawing goes deeper than the usual stack of a Java thread is made for. */
    private const val STACK = 8L * 1024 * 1024

    private const val FLAGS = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE

    /** Somebody wants a drawing that has not been started yet. */
    private val isAsked = AtomicBoolean()

    private val worker = Executors.newSingleThreadExecutor { Thread(null, it, "widgets", STACK) }

    /**
     * Fills each of [pixels] with a picture of the widget at the same place in [ids], in the size there
     * in [sizes], which has a width and a height for each. [kinds] are places in [KINDS]. A dp is as
     * many pixels as [scales] says. Wants every widget there is. Answers in JSON, or not at all when it failed.
     */
    private external fun draw(
        files: String,
        cache: String,
        ids: IntArray,
        kinds: IntArray,
        sizes: IntArray,
        scales: FloatArray,
        onLight: Boolean,
        pixels: Array<ByteBuffer>,
    ): String?

    private external fun fetch(files: String, cache: String)

    /** Runs [work] in the background, one after the other. */
    fun later(work: () -> Unit) = worker.execute(work)

    /** Updates every forecast that should be newer by now. Blocks. */
    fun fetch(context: Context) = fetch(context.filesDir.path, context.cacheDir.path)

    /** The number of every widget there is, with its place in [KINDS]. */
    fun placed(context: Context): List<Pair<Int, Int>> {
        val manager = AppWidgetManager.getInstance(context) ?: return emptyList()
        return KINDS.flatMapIndexed { kind, provider ->
            manager.getAppWidgetIds(ComponentName(context, provider)).map { it to kind }
        }
    }

    /** One size of one widget, drawn with [scale] pixels to a dp. */
    private class Sheet(val id: Int, val kind: Int, val size: SizeF, val scale: Float) {
        val width = (size.width * scale).roundToInt()
        val height = (size.height * scale).roundToInt()
        val pixels: ByteBuffer = ByteBuffer.allocateDirect(width * height * 4)
    }

    /** Draws every widget there is. Says in how many seconds to update the forecast, if one is wanted. */
    fun update(context: Context): Long? {
        val manager = AppWidgetManager.getInstance(context) ?: return null
        val screen = context.resources.displayMetrics
        val room = SHARE * screen.widthPixels * screen.heightPixels
        val sheets = placed(context).flatMap { (id, kind) ->
            val sizes = sizes(manager.getAppWidgetOptions(id))
            val full = sizes.sumOf { (it.width * it.height).toDouble() }.toFloat() * screen.density * screen.density
            val scale = screen.density * min(1f, sqrt(room / full))
            sizes.map { Sheet(id, kind, it, scale) }
        }

        // Even without any, as the app wants to know that too.
        val answer = draw(
            context.filesDir.path,
            context.cacheDir.path,
            sheets.map { it.id }.toIntArray(),
            sheets.map { it.kind }.toIntArray(),
            sheets.flatMap { listOf(it.width, it.height) }.toIntArray(),
            sheets.map { it.scale }.toFloatArray(),
            isWallpaperLight(context),
            sheets.map { it.pixels }.toTypedArray(),
        ) ?: return null
        val json = JSONObject(answer)
        val zones = json.getJSONArray("zones")
        for ((id, own) in sheets.withIndex().groupBy { it.value.id }) {
            val views = own.associate { (i, sheet) ->
                val picture = Bitmap.createBitmap(sheet.width, sheet.height, Bitmap.Config.ARGB_8888)
                picture.copyPixelsFromBuffer(sheet.pixels)
                // Zones are measured in the pixels of the picture, which can be smaller than the screen's.
                sheet.size to views(context, picture, zones.getJSONArray(i), screen.density / sheet.scale)
            }
            manager.updateAppWidget(id, together(views))
        }
        return if (json.isNull("wait")) null else json.getLong("wait")
    }

    /** Whether words on the wallpaper should be dark. Older versions of Android do not say. */
    private fun isWallpaperLight(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return false
        val colors = WallpaperManager.getInstance(context).getWallpaperColors(WallpaperManager.FLAG_SYSTEM)
        return colors != null && colors.colorHints and WallpaperColors.HINT_SUPPORTS_DARK_TEXT != 0
    }

    /**
     * Draws every widget from what is saved, and has the forecast updated when it is time. In the
     * background, and only once when several ask at the same time, as every kind of widget does after
     * the phone starts. Then calls [done].
     */
    fun refresh(context: Context, done: () -> Unit = {}) {
        isAsked.set(true)
        later {
            try {
                if (isAsked.getAndSet(false)) update(context)?.let { RefreshJob.schedule(context, it) }
            } finally {
                done()
            }
        }
    }

    /** The sizes a widget can have, in dp, such as one for each way to hold the phone. */
    private fun sizes(options: Bundle): List<SizeF> {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            @Suppress("DEPRECATION")
            val given = options.getParcelableArrayList<SizeF>(AppWidgetManager.OPTION_APPWIDGET_SIZES)
            if (!given.isNullOrEmpty()) return given.distinct()
        }
        fun size(width: String, height: String) =
            SizeF(options.getInt(width).toFloat(), options.getInt(height).toFloat())
        val upright = size(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT)
        val sideways = size(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH, AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT)
        return listOf(upright, sideways).filter { it.width > 0 && it.height > 0 }.distinct().ifEmpty { listOf(USUAL) }
    }

    /** One widget that picks the views that fit it. */
    private fun together(views: Map<SizeF, RemoteViews>): RemoteViews = when {
        views.size == 1 -> views.values.first()
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> RemoteViews(views)
        // First for a phone on its side, then upright.
        else -> RemoteViews(views.getValue(views.keys.maxBy { it.width }), views.getValue(views.keys.minBy { it.width }))
    }

    private fun views(context: Context, picture: Bitmap, zones: JSONArray, stretch: Float): RemoteViews {
        val views = RemoteViews(context.packageName, R.layout.widget)
        views.setImageViewBitmap(R.id.picture, picture)
        // The launcher may still have the zones of the last drawing.
        views.removeAllViews(R.id.zones)
        for (i in 0 until zones.length()) {
            val zone = zones.getJSONObject(i)
            val inset = zone.getJSONArray("inset")
            val (left, top, right, bottom) = List(4) { (inset.getInt(it) * stretch).roundToInt() }
            val view = RemoteViews(context.packageName, R.layout.widget_zone)
            view.setViewPadding(R.id.zone, left, top, right, bottom)
            view.setContentDescription(R.id.target, zone.getString("label"))
            view.setOnClickPendingIntent(R.id.target, open(context, zone.getString("link")))
            views.addView(R.id.zones, view)
        }
        return views
    }

    private fun open(context: Context, link: String): PendingIntent =
        PendingIntent.getActivity(context, 0, toApp(context, link), FLAGS)

    /** Opens the app at one of its own links. */
    fun toApp(context: Context, link: String): Intent =
        Intent(Intent.ACTION_VIEW, Uri.parse(link), context, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
}
