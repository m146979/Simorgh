# Jackson (used by the Tauri plugin base) references JDK-only
# java.beans classes (ConstructorProperties, Transient, ...) that
# do not exist on Android; they are never loaded at runtime there.
-dontwarn java.beans.**

# Tauri instantiates the plugin class by name via reflection and
# scans @Command methods; keep them from R8 obfuscation/removal.
-keep class com.madriztra.madifywebview.** { *; }
-keep @app.tauri.annotation.TauriPlugin class * { *; }
-keep @app.tauri.annotation.Command class * { *; }
-keep class * {
    @app.tauri.annotation.Command <methods>;
}
