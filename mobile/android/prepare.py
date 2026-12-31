#!/usr/bin/env python3
"""Run after `cargo tauri android init`, from the repository root: our activity, service, icons,
permissions and build settings in gen/android. Do not run `cargo tauri icon` afterwards."""
import shutil
from pathlib import Path

here = Path("mobile/android")
app = Path("gen/android/app")
res = app / "src/main/res"

for name in ("MainActivity.kt", "GenerationService.kt"):
    shutil.copy(here / name, app / "src/main/java/com/louisdev/arnis" / name)

for old in list(res.glob("*/ic_launcher*")):
    old.unlink()
shutil.copytree(here / "res", res, dirs_exist_ok=True)


def change(path, after, add):
    text = path.read_text()
    if add not in text:
        assert after in text, (path, after)
        path.write_text(text.replace(after, after + add, 1))


manifest = app / "src/main/AndroidManifest.xml"
change(manifest, '<uses-permission android:name="android.permission.INTERNET" />', "".join(
    f'\n    <uses-permission android:name="android.permission.{p}" />'
    for p in ("FOREGROUND_SERVICE", "FOREGROUND_SERVICE_DATA_SYNC", "WAKE_LOCK")))
change(manifest, 'android:icon="@mipmap/ic_launcher"', '\n        android:roundIcon="@mipmap/ic_launcher_round"')
change(manifest, "</activity>\n", '''
        <service
            android:name=".GenerationService"
            android:exported="false"
            android:foregroundServiceType="dataSync" />
''')

gradle = app / "build.gradle.kts"
change(gradle, "compileSdk = 36\n", '    buildToolsVersion = "36.0.0"\n    ndkVersion = "27.3.13750724"\n'
       "    // the engine is a program inside the APK: Android only runs it once unpacked\n"
       "    packaging { jniLibs { useLegacyPackaging = true } }\n")
# Tauri's own library modules would otherwise ask for another build-tools version
change(Path("gen/android/build.gradle.kts"), 'tasks.register("clean").configure {\n    delete("build")\n}\n', '''
subprojects {
    afterEvaluate {
        extensions.findByType(com.android.build.gradle.BaseExtension::class.java)?.buildToolsVersion = "36.0.0"
    }
}
''')
change(Path("gen/android/gradle.properties"), "android.nonFinalResIds=false", "\nandroid.builder.sdkDownload=false\n")
# the Gradle the wrapper fetches, checked against its published sum
change(Path("gen/android/gradle/wrapper/gradle-wrapper.properties"), "gradle-8.14.3-bin.zip",
       "\ndistributionSha256Sum=bd71102213493060956ec229d946beee57158dbd89d0e62b91bca0fa2c5f3531")
# worlds fall back to the app's own folder where Download/Arnis is not writable: shareable too
change(res / "xml/file_paths.xml", 'xmlns:android="http://schemas.android.com/apk/res/android">',
       '\n  <files-path name="worlds" path="worlds/" />')
