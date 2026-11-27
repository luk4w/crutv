<p align="center">
  <img src="banner.png" alt="Cru TV">
</p>

<p align="center">
  A tiny Android TV launcher written in Rust.<br>
  <b>No ads, no Gradle.</b>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-2024-b7410e?logo=rust&logoColor=white" alt="Rust 2024">
  <img src="https://img.shields.io/badge/Android-8%2B-3ddc84?logo=android&logoColor=white" alt="Android 8+">
  <img src="https://img.shields.io/badge/APK-~1.7%20MB-d62826" alt="APK ~1.7 MB">
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license">
</p>

## Building

Requires Rust, [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), the Android SDK (platform 36, build-tools, NDK) and JDK 17+.
The build script is PowerShell (Windows).

```powershell
rustup target add aarch64-linux-android armv7-linux-androideabi
.\build.ps1
```

The APK is written to `build\crutv.apk`.

## Installing

Enable network debugging on the TV, then:

```powershell
.\build.ps1 -Install -SetHome -Device 192.168.0.50
```

## Controls

| Button | Action |
|---|---|
| D-pad | Move focus |
| OK | Open app |
| Hold OK / Menu | App options |
| Back | Close menu |
