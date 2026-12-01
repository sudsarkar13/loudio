package io.github.sudsarkar13.loudio

// Implemented in src-tauri/src/dictation_jni.rs, inside the app's own library.
object DictationEngine {
  init {
    System.loadLibrary("loudio_lib")
  }

  @JvmStatic external fun transcribe(dataDir: String, samples: FloatArray): String
}
