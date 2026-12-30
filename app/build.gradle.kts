
plugins { id("com.android.application"); id("org.jetbrains.kotlin.android") }
android {
 namespace="com.simoesctt.vitrea"; compileSdk=34
 defaultConfig { applicationId="com.simoesctt.vitrea"; minSdk=26; targetSdk=34; versionCode=3; versionName="1.2.0" }
 signingConfigs { create("release") {
   val kp=System.getenv("KEYSTORE_PATH")
   if (!kp.isNullOrEmpty()) { storeFile=file(kp); storePassword=System.getenv("KEYSTORE_PASSWORD"); keyAlias=System.getenv("KEY_ALIAS") ?: "vitrea"; keyPassword=System.getenv("KEY_PASSWORD") }
 } }
 compileOptions { sourceCompatibility=JavaVersion.VERSION_17; targetCompatibility=JavaVersion.VERSION_17 }
 kotlinOptions { jvmTarget="17" }
 buildTypes { release { isMinifyEnabled=false
   if (!System.getenv("KEYSTORE_PATH").isNullOrEmpty()) signingConfig=signingConfigs.getByName("release") } }
}
