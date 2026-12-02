package io.github.sudsarkar13.loudio

import android.Manifest
import android.accessibilityservice.AccessibilityService
import android.content.ClipData
import android.content.ClipboardManager
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.ImageView
import android.widget.Toast
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.Executors
import kotlin.math.abs

// Copied into the generated project by scripts/build-android.sh.
//
// Shows a button while a text field has focus. Hold it, speak, release: the
// speech is transcribed on the phone and typed into that field. It looks only at
// the focused field, never at password fields, and logs nothing that was said.
class DictationService : AccessibilityService() {
  private val main = Handler(Looper.getMainLooper())
  private val worker = Executors.newSingleThreadExecutor()
  private val update = Runnable { updateButton() }

  private var button: ImageView? = null
  private var target: AccessibilityNodeInfo? = null
  private var recording: Recording? = null
  private var transcribing = false

  override fun onServiceConnected() = updateButton()

  override fun onAccessibilityEvent(event: AccessibilityEvent) {
    // Focus changes arrive in bursts; look once they settle.
    main.removeCallbacks(update)
    main.postDelayed(update, 150)
  }

  override fun onInterrupt() = Unit

  override fun onDestroy() {
    main.removeCallbacks(update)
    recording?.stop()
    recording = null
    hideButton()
    worker.shutdown()
    super.onDestroy()
  }

  private fun focusedField(): AccessibilityNodeInfo? =
    findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.takeIf { it.isEditable && !it.isPassword }

  private fun updateButton() {
    // The button must not vanish from under a finger or during transcription.
    if (recording != null || transcribing) return
    if (focusedField() != null) showButton() else hideButton()
  }

  private fun showButton() {
    if (button != null) return
    val size = (56 * resources.displayMetrics.density).toInt()
    val view =
      ImageView(this).apply {
        setImageResource(android.R.drawable.ic_btn_speak_now)
        scaleType = ImageView.ScaleType.CENTER
        contentDescription = "Hold to dictate"
        background = circle(IDLE)
        setOnTouchListener { _, event -> onTouch(event) }
      }
    val layout =
      WindowManager.LayoutParams(
        size,
        size,
        WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
        WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
        PixelFormat.TRANSLUCENT,
      )
    layout.gravity = Gravity.END or Gravity.CENTER_VERTICAL
    windows().addView(view, layout)
    button = view
  }

  private fun hideButton() {
    button?.let { windows().removeView(it) }
    button = null
  }

  private fun windows() = getSystemService(WINDOW_SERVICE) as WindowManager

  private fun circle(color: Int) =
    GradientDrawable().apply {
      shape = GradientDrawable.OVAL
      setColor(color)
    }

  private fun onTouch(event: MotionEvent): Boolean {
    when (event.actionMasked) {
      MotionEvent.ACTION_DOWN -> start()
      MotionEvent.ACTION_UP -> finish()
      MotionEvent.ACTION_CANCEL -> cancel()
    }
    return true
  }

  private fun start() {
    if (transcribing || recording != null) return
    if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
      say("Open Loudio and allow the microphone first.")
      return
    }
    // Remembered now: focus may move while the speech is being transcribed.
    target = focusedField() ?: return
    recording = Recording.start()
    Log.i(TAG, "recording started=${recording != null}")
    if (recording == null) say("The microphone is not available.") else paint(RECORDING)
  }

  private fun cancel() {
    recording?.stop()
    recording = null
    paint(IDLE)
    updateButton()
  }

  private fun finish() {
    val current = recording ?: return
    recording = null
    val samples = testSamples() ?: current.stop()
    current.stop()

    // Length and loudness only; what was said is never logged.
    Log.i(TAG, "captured %.1fs peak=%.3f".format(samples.size / SAMPLE_RATE.toFloat(), samples.maxOfOrNull { abs(it) } ?: 0f))
    val problem =
      when {
        samples.size < SAMPLE_RATE / 3 -> "Hold the button while you speak."
        samples.all { abs(it) < SILENCE } -> "No sound came from the microphone."
        else -> null
      }
    if (problem != null) {
      say(problem)
      paint(IDLE)
      updateButton()
      return
    }

    transcribing = true
    paint(WORKING)
    val field = target
    val dataDir = applicationInfo.dataDir
    worker.execute {
      val result =
        try {
          DictationEngine.transcribe(dataDir, samples)
        } catch (error: Throwable) {
          "error:The speech engine could not start."
        }
      main.post { deliver(field, result) }
    }
  }

  private fun deliver(field: AccessibilityNodeInfo?, result: String) {
    transcribing = false
    paint(IDLE)
    Log.i(TAG, "result chars=${result.length} error=${result.startsWith("error:")}")
    when {
      result.startsWith("error:") -> say(result.removePrefix("error:"))
      result.isBlank() -> say("Nothing was recognised.")
      field == null || !type(field, result) -> {
        // What was said is never thrown away because typing failed.
        val clipboard = getSystemService(CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText("Loudio dictation", result))
        say("Copied. Paste it where you want it.")
      }
    }
    updateButton()
  }

  /** Inserts at the cursor, replacing any selection. */
  private fun type(field: AccessibilityNodeInfo, spoken: String): Boolean {
    if (!field.refresh()) return false
    val showingHint = Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && field.isShowingHintText
    val existing = if (showingHint) "" else field.text?.toString().orEmpty()
    val start = field.textSelectionStart.takeIf { it in 0..existing.length } ?: existing.length
    val end = field.textSelectionEnd.takeIf { it in start..existing.length } ?: start
    val before = existing.substring(0, start)
    val text = if (before.isEmpty() || before.last().isWhitespace()) spoken else " $spoken"

    val replace = Bundle()
    replace.putCharSequence(
      AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE,
      before + text + existing.substring(end),
    )
    if (!field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, replace)) return false

    val cursor = Bundle()
    cursor.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, start + text.length)
    cursor.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, start + text.length)
    field.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, cursor)
    return true
  }

  /**
   * Debug builds only: a 16 kHz mono wav at files/dictation-test.wav stands in
   * for the microphone, so an emulator without audio can test the rest.
   */
  private fun testSamples(): FloatArray? {
    if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE == 0) return null
    val file = File(filesDir, "dictation-test.wav")
    if (!file.isFile) return null
    val bytes = file.readBytes()
    if (bytes.size <= WAV_HEADER) return null
    val shorts =
      ByteBuffer.wrap(bytes, WAV_HEADER, bytes.size - WAV_HEADER)
        .order(ByteOrder.LITTLE_ENDIAN)
        .asShortBuffer()
    return FloatArray(shorts.remaining()) { shorts.get(it) / 32768f }
  }

  private fun paint(color: Int) {
    button?.background = circle(color)
  }

  private fun say(message: String) = Toast.makeText(this, message, Toast.LENGTH_LONG).show()

  /** Collects 16 kHz mono audio on its own thread until stopped. */
  private class Recording private constructor(private val recorder: AudioRecord) {
    private val chunks = ArrayList<ShortArray>()
    @Volatile private var running = true
    private var result: FloatArray? = null

    private val reader = Thread {
      var total = 0
      val buffer = ShortArray(1600)
      while (running && total < SAMPLE_RATE * MAX_SECONDS) {
        val count = recorder.read(buffer, 0, buffer.size)
        if (count <= 0) break
        chunks.add(buffer.copyOf(count))
        total += count
      }
    }

    /** Safe to call twice; the second call returns the same audio. */
    fun stop(): FloatArray {
      result?.let { return it }
      running = false
      reader.join()
      recorder.stop()
      recorder.release()
      val samples = FloatArray(chunks.sumOf { it.size })
      var index = 0
      for (chunk in chunks) for (value in chunk) samples[index++] = value / 32768f
      result = samples
      return samples
    }

    companion object {
      @android.annotation.SuppressLint("MissingPermission")
      fun start(): Recording? {
        val minimum =
          AudioRecord.getMinBufferSize(
            SAMPLE_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
          )
        if (minimum <= 0) return null
        val recorder =
          AudioRecord(
            MediaRecorder.AudioSource.VOICE_RECOGNITION,
            SAMPLE_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
            minimum * 4,
          )
        if (recorder.state != AudioRecord.STATE_INITIALIZED) {
          recorder.release()
          return null
        }
        recorder.startRecording()
        return Recording(recorder).also { it.reader.start() }
      }
    }
  }

  private companion object {
    const val TAG = "LoudioDictation"
    const val SAMPLE_RATE = 16000
    const val MAX_SECONDS = 120
    const val SILENCE = 0.002f
    const val WAV_HEADER = 44
    val IDLE = Color.parseColor("#2F81F7")
    val RECORDING = Color.parseColor("#E5484D")
    val WORKING = Color.parseColor("#6B7280")
  }
}
