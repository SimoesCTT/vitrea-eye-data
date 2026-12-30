
plugins { id("com.android.application"); id("org.jetbrains.kotlin.android") }
android {
 namespace="com.simoesctt.vitrea"; compileSdk=34
 defaultConfig { applicationId="com.simoesctt.vitrea"; minSdk=26; targetSdk=34; versionCode=1; versionName="1.0.0" }
 signingConfigs { create("release") {
   val kp=System.getenv("KEYSTORE_PATH")
   if (!kp.isNullOrEmpty()) { storeFile=file(kp); storePassword=System.getenv("KEYSTORE_PASSWORD"); keyAlias=System.getenv("KEY_ALIAS") ?: "vitrea"; keyPassword=System.getenv("KEY_PASSWORD") }
 } }
 buildTypes { release { isMinifyEnabled=false
   signingConfig=if (!System.getenv("KEYSTORE_PATH").isNullOrEmpty()) signingConfigs.getByName("release") else signingConfigs.getByName("debug") } }
}
dependencies { implementation("androidx.core:core-ktx:1.13.1") }
