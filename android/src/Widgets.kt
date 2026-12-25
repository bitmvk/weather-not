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
import android.util.Log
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

internal sealed interface NextUpdate {
    data object NotWanted : NextUpdate

    data class DueIn(val seconds: Long) : NextUpdate

    data object TryAgainAfterAFailure : NextUpdate
}

internal object Widgets {
    init {
        System.loadLibrary("weather_not")
    }

    private const val LOG_TAG = "Widgets"

    private val DP_FOR_A_LAUNCHER_THAT_SAYS_NOTHING = SizeF(360f, 180f)

    private const val SCREENS_ANDROID_ALLOWS_PER_WIDGET = 1.5f
    private const val SCREENS_OF_PIXELS_PER_WIDGET = 0.8f * SCREENS_ANDROID_ALLOWS_PER_WIDGET

    private const val STACK_BYTES_THAT_LAYOUT_NEEDS = 8L * 1024 * 1024

    private val aDrawingHasNotStartedYet = AtomicBoolean()

    private val oneAfterTheOther =
        Executors.newSingleThreadExecutor { Thread(null, it, "widgets", STACK_BYTES_THAT_LAYOUT_NEEDS) }

    fun interface Display {
        fun show(id: Int, pixelsOfEachPicture: Array<ByteBuffer>, zonesOfEachPicture: String)
    }

    private external fun draw(
        files: String,
        cache: String,
        idOfEachPicture: IntArray,
        kindOfEachPicture: IntArray,
        widthAndHeightOfEachPicture: IntArray,
        pixelsPerDpOfEachPicture: FloatArray,
        isWallpaperLight: Boolean,
        isDark: Boolean,
        tones: IntArray,
        display: Display,
    ): Long?

    private external fun fetch(files: String, cache: String)

    fun later(work: () -> Unit) = oneAfterTheOther.execute(work)

    fun fetchBlocking(context: Context) {
        try {
            fetch(context.filesDir.path, context.cacheDir.path)
        } catch (failure: Throwable) {
            Log.e(LOG_TAG, "The forecast could not be updated", failure)
        }
    }

    fun placed(context: Context): List<PlacedWidget> {
        val manager = AppWidgetManager.getInstance(context) ?: return emptyList()
        return KINDS.flatMapIndexed { kind, provider ->
            manager.getAppWidgetIds(ComponentName(context, provider)).map { PlacedWidget(it, kind) }
        }
    }

    data class PlacedWidget(val id: Int, val placeInKinds: Int)

    private class Sheet(val size: SizeF, val pixelsPerDp: Float) {
        val width = (size.width * pixelsPerDp).roundToInt()
        val height = (size.height * pixelsPerDp).roundToInt()

        fun bitmapWith(pixels: ByteBuffer): Bitmap =
            Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).apply { copyPixelsFromBuffer(pixels) }
    }

    fun drawAll(context: Context): NextUpdate = try {
        drawAllOrThrow(context)?.let(NextUpdate::DueIn) ?: NextUpdate.NotWanted
    } catch (failure: Throwable) {
        Log.e(LOG_TAG, "The widgets could not be drawn", failure)
        NextUpdate.TryAgainAfterAFailure
    }

    private fun drawAllOrThrow(context: Context): Long? {
        val manager = AppWidgetManager.getInstance(context) ?: return null
        val density = context.resources.displayMetrics.density
        val sheetsByWidget = placed(context).associateWith { sheets(context, manager.getAppWidgetOptions(it.id)) }
        val sheetsById = sheetsByWidget.mapKeys { (widget, _) -> widget.id }
        val pictures = sheetsByWidget.flatMap { (widget, sheets) -> sheets.map { widget to it } }
        val display = Display { id, pixelsOfEachPicture, zonesOfEachPicture ->
            val zones = JSONArray(zonesOfEachPicture)
            val views = sheetsById.getValue(id).withIndex().associate { (i, sheet) ->
                val screenPixelsPerPicturePixel = density / sheet.pixelsPerDp
                val picture = sheet.bitmapWith(pixelsOfEachPicture[i])
                sheet.size to views(context, picture, zones.getJSONArray(i), screenPixelsPerPicturePixel)
            }
            manager.updateAppWidget(id, together(views))
        }
        return draw(
            context.filesDir.path,
            context.cacheDir.path,
            pictures.map { (widget, _) -> widget.id }.toIntArray(),
            pictures.map { (widget, _) -> widget.placeInKinds }.toIntArray(),
            pictures.flatMap { (_, sheet) -> listOf(sheet.width, sheet.height) }.toIntArray(),
            pictures.map { (_, sheet) -> sheet.pixelsPerDp }.toFloatArray(),
            isWallpaperLight(context),
            Appearance.isDark(context),
            Appearance.tones(context),
            display,
        )
    }

    private fun sheets(context: Context, options: Bundle): List<Sheet> {
        val screen = context.resources.displayMetrics
        val mostPixels = SCREENS_OF_PIXELS_PER_WIDGET * screen.widthPixels * screen.heightPixels
        val sizes = sizes(options)
        val sharpPixels = sizes.sumOf { (it.width * it.height).toDouble() }.toFloat() * screen.density * screen.density
        val pixelsPerDp = screen.density * min(1f, sqrt(mostPixels / sharpPixels))
        return sizes.map { Sheet(it, pixelsPerDp) }
    }

    private fun isWallpaperLight(context: Context): Boolean {
        val androidSays = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
        if (!androidSays) return false
        val colors = WallpaperManager.getInstance(context).getWallpaperColors(WallpaperManager.FLAG_SYSTEM)
        return colors != null && colors.colorHints and WallpaperColors.HINT_SUPPORTS_DARK_TEXT != 0
    }

    fun refresh(context: Context, done: () -> Unit = {}) {
        aDrawingHasNotStartedYet.set(true)
        later {
            try {
                val nobodyElseDrewSince = aDrawingHasNotStartedYet.getAndSet(false)
                if (nobodyElseDrewSince) RefreshJob.schedule(context, drawAll(context))
            } finally {
                done()
            }
        }
    }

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
        return listOf(upright, sideways)
            .filter { it.width > 0 && it.height > 0 }
            .distinct()
            .ifEmpty { listOf(DP_FOR_A_LAUNCHER_THAT_SAYS_NOTHING) }
    }

    private fun together(viewsBySize: Map<SizeF, RemoteViews>): RemoteViews {
        if (viewsBySize.size == 1) return viewsBySize.values.first()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) return RemoteViews(viewsBySize)
        val sideways = viewsBySize.getValue(viewsBySize.keys.maxBy { it.width })
        val upright = viewsBySize.getValue(viewsBySize.keys.minBy { it.width })
        return RemoteViews(sideways, upright)
    }

    private fun views(
        context: Context,
        picture: Bitmap,
        zones: JSONArray,
        screenPixelsPerPicturePixel: Float,
    ): RemoteViews {
        val views = RemoteViews(context.packageName, R.layout.widget)
        views.setImageViewBitmap(R.id.picture, picture)
        val zonesTheLauncherMayStillHaveFromTheLastDrawing = R.id.zones
        views.removeAllViews(zonesTheLauncherMayStillHaveFromTheLastDrawing)
        for (i in 0 until zones.length()) {
            views.addView(R.id.zones, zoneView(context, zones.getJSONObject(i), screenPixelsPerPicturePixel))
        }
        return views
    }

    private fun zoneView(context: Context, zone: JSONObject, screenPixelsPerPicturePixel: Float): RemoteViews {
        val inset = zone.getJSONArray("inset")
        val (left, top, right, bottom) = List(4) { (inset.getInt(it) * screenPixelsPerPicturePixel).roundToInt() }
        val view = RemoteViews(context.packageName, R.layout.widget_zone)
        val placeInAWayThatAlsoWorksBeforeAndroid12 = view::setViewPadding
        placeInAWayThatAlsoWorksBeforeAndroid12(R.id.zone, left, top, right, bottom)
        view.setContentDescription(R.id.target, zone.getString("label"))
        view.setOnClickPendingIntent(R.id.target, opensTheApp(context, zone.getString("link")))
        return view
    }

    private fun opensTheApp(context: Context, link: String): PendingIntent {
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        return PendingIntent.getActivity(context, 0, toApp(context, link), flags)
    }

    fun toApp(context: Context, link: String): Intent =
        Intent(Intent.ACTION_VIEW, Uri.parse(link), context, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
}
