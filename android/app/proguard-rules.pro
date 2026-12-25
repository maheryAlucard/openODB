# Preserve UniFFI generated bindings and Kotlin/Rust callbacks.
-keep class uniffi.** { *; }
-keep class com.openobd.app.core.ObdCoreBridge$FfiTransportAdapter { *; }
-keep class com.openobd.app.core.ObdSessionService { *; }

# Preserve JNA native runtime and Structure reflection used by UniFFI.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.Structure { *; }
-keepclassmembers class * extends com.sun.jna.Structure {
    public <fields>;
}
-keepclasseswithmembernames,includedescriptorclasses class * {
    native <methods>;
}
-dontwarn java.awt.**
-dontwarn javax.naming.**
-dontwarn com.sun.jna.**

# Preserve usb-serial-for-android drivers discovered via reflection/XML.
-keep class com.hoho.android.usbserial.** { *; }
-dontwarn com.hoho.android.usbserial.**
