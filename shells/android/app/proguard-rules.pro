# Preserve Kibanno zero-trust bridge JavascriptInterface entrypoint
-keepclassmembers class dev.kibanno.shell.bridge.KibannoJsBridge {
    @android.webkit.JavascriptInterface <methods>;
}
-keep class dev.kibanno.protocol.** { *; }
