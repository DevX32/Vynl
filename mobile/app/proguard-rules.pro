

-keep class com.vynl.mobile.CatalogueBridge { *; }
-keepclasseswithmembernames class com.vynl.mobile.CatalogueBridge {
    native <methods>;
}

-keep class com.google.mlkit.** { *; }
-keep class com.google.android.gms.internal.mlkit_*.** { *; }
-keep class com.google.android.libraries.barhopper.** { *; }
-keep class com.google.barhopper.** { *; }
-keep class com.google.photos.vision.barhopper.** { *; }
-keepattributes *Annotation*, Exceptions, InnerClasses, Signature
