package com.host39.rolodex

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ImageDecoder
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.nio.ByteBuffer
import kotlin.math.max

/** Called from `rolodex/images.py`, with the limits of the desktop module. */
object Photos {
    private const val MAX_PIXELS = 40_000_000L
    private const val THUMBNAIL = 256
    private val formats = setOf("image/jpeg", "image/png", "image/webp")

    private class Refused : IOException()

    @JvmStatic
    fun valid(payload: ByteArray, mime: String): Boolean =
        mime in formats &&
            try {
                decode(payload) { info ->
                    val pixels = info.size.width.toLong() * info.size.height
                    if (info.mimeType != mime || info.isAnimated || pixels > MAX_PIXELS) throw Refused()
                }.recycle()
                true
            } catch (_: IOException) {
                false
            }

    @JvmStatic
    fun thumbnail(payload: ByteArray): ByteArray {
        val photo = decode(payload) {}
        val flat = Bitmap.createBitmap(photo.width, photo.height, Bitmap.Config.ARGB_8888)
        Canvas(flat).apply {
            drawColor(Color.WHITE)
            drawBitmap(photo, 0f, 0f, null)
        }
        return ByteArrayOutputStream()
            .also { flat.compress(Bitmap.CompressFormat.JPEG, 85, it) }
            .toByteArray()
    }

    /** Reads every byte, turns the photo upright and keeps only a small copy in memory. */
    private fun decode(payload: ByteArray, check: (ImageDecoder.ImageInfo) -> Unit): Bitmap {
        var refused = false
        val bitmap =
            ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(payload))) { decoder, info, _ ->
                try {
                    check(info)
                } catch (_: Refused) {
                    refused = true
                }
                val longest = max(info.size.width, info.size.height)
                if (refused || longest > THUMBNAIL) {
                    val scale = THUMBNAIL.toDouble() / longest
                    decoder.setTargetSize(
                        max(1, (info.size.width * scale).toInt()),
                        max(1, (info.size.height * scale).toInt()),
                    )
                }
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            }
        if (refused) throw Refused()
        return bitmap
    }
}
