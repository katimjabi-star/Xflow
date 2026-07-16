# Native libraries placeholder

The UniFFI Kotlin binding in this AAR loads `libxvoice_ffi.so` at runtime via JNA.
Cross-compiled Android shared libraries are not built yet (Phase 5 next-step), so
this directory ships empty and the AAR compiles without them.

To produce the arm64 library, from the repo root:

```sh
cargo install cargo-ndk
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a -o bindings/android/src/main/jniLibs build --release -p xvoice-ffi
```

Add further ABIs as needed:

```sh
rustup target add armv7-linux-androideabi x86_64-linux-android
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o bindings/android/src/main/jniLibs build --release -p xvoice-ffi
```

`cargo ndk` writes `<abi>/libxvoice_ffi.so` subdirectories here; the Gradle build
then packages them into the AAR automatically. Requires ANDROID_NDK_HOME pointing
at the NDK installed under the Android SDK (`~/Library/Android/sdk/ndk/<version>`).
