package io.github.bitmvk.weathernot

import android.app.PendingIntent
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

    private val worker = Executors.newSingleThreadExecutor { Thread(null, it, "widgets", STACK) }

    /**
     * Fills each of [pixels] with a picture of the size at the same place in [sizes], which has a
     * width and a height for each. Answers in JSON, or not at all when it failed.
     */
    private external fun draw(
        files: String,
        cache: String,
        sizes: IntArray,
        scale: Float,
        pixels: Array<ByteBuffer>,
        rewrite: Boolean,
    ): String?

    private external fun fetch(files: String, cache: String)

    /** Runs [work] in the background, one after the other. */
    fun later(work: () -> Unit) = worker.execute(work)

    /** Downloads the forecast if there should be a newer one. Blocks. */
    fun fetch(context: Context) = fetch(context.filesDir.path, context.cacheDir.path)

    /**
     * Draws every widget there is. With [rewrite], Barry writes something else. True when there
     * should be a newer forecast by now.
     */
    fun update(context: Context, rewrite: Boolean = false): Boolean {
        val manager = AppWidgetManager.getInstance(context) ?: return false
        val ids = manager.getAppWidgetIds(ComponentName(context, ForecastWidget::class.java))
        if (ids.isEmpty()) return false
        val wanted = ids.associateWith { sizes(manager.getAppWidgetOptions(it)) }
        val sizes = wanted.values.flatten().distinct()

        val screen = context.resources.displayMetrics
        val room = SHARE * screen.widthPixels * screen.heightPixels
        val full = sizes.sumOf { (it.width * it.height).toDouble() }.toFloat() * screen.density * screen.density
        val scale = screen.density * min(1f, sqrt(room / full))
        val pixels = sizes.map { intArrayOf((it.width * scale).roundToInt(), (it.height * scale).roundToInt()) }
        val buffers = pixels.map { (width, height) -> ByteBuffer.allocateDirect(width * height * 4) }

        val answer = draw(
            context.filesDir.path,
            context.cacheDir.path,
            pixels.flatMap { it.asIterable() }.toIntArray(),
            scale,
            buffers.toTypedArray(),
            rewrite,
        ) ?: return false
        val json = JSONObject(answer)
        val zones = json.getJSONArray("zones")
        // Zones are measured in the pixels of the picture, which can be smaller than the screen's.
        val stretch = screen.density / scale
        val views = sizes.indices.associate { i ->
            val (width, height) = pixels[i]
            val picture = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
            picture.copyPixelsFromBuffer(buffers[i])
            sizes[i] to views(context, picture, zones.getJSONArray(i), stretch)
        }
        for ((id, own) in wanted) {
            manager.updateAppWidget(id, together(own.associateWith { views.getValue(it) }))
        }
        return json.getBoolean("due")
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
            val tap = if (zone.isNull("link")) rewrite(context) else open(context, zone.getString("link"))
            view.setOnClickPendingIntent(R.id.target, tap)
            views.addView(R.id.zones, view)
        }
        return views
    }

    private fun rewrite(context: Context): PendingIntent {
        val intent = Intent(ForecastWidget.REWRITE, null, context, ForecastWidget::class.java)
        return PendingIntent.getBroadcast(context, 0, intent.addFlags(Intent.FLAG_RECEIVER_FOREGROUND), FLAGS)
    }

    private fun open(context: Context, link: String): PendingIntent {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(link), context, MainActivity::class.java)
        return PendingIntent.getActivity(context, 0, intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), FLAGS)
    }
}
