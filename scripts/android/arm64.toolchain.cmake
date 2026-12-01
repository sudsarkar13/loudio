# whisper-rs-sys forwards only CMAKE_* variables to CMake, so the NDK toolchain
# never learns the architecture and silently builds 32-bit. Set it here.
set(ANDROID_ABI arm64-v8a)
set(ANDROID_PLATFORM android-24)
include("$ENV{NDK_HOME}/build/cmake/android.toolchain.cmake")
