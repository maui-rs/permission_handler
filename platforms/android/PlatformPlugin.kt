package rs.maui.permission_handler

import android.app.Activity
import android.content.*
import android.os.Build
import org.json.*
import rs.maui.generated.MauiPluginHost

object PlatformPlugin {
    fun attach() {
        MauiPluginHost.register("permission_handler") { activity, _, args, finish ->
            invoke(activity, args.getJSONObject(0), finish)
        }
    }

    fun detach() {}

    private val api
        get() = Build.VERSION.SDK_INT

    private fun scopes(p: String): List<String> {
        val names =
            when (p) {
                "camera" -> "CAMERA"
                "contacts" -> "READ_CONTACTS WRITE_CONTACTS GET_ACCOUNTS"
                "location",
                "locationWhenInUse" -> "ACCESS_COARSE_LOCATION ACCESS_FINE_LOCATION"
                "locationAlways" ->
                    if (api >= 29) "ACCESS_BACKGROUND_LOCATION" else "ACCESS_FINE_LOCATION"
                "calendar",
                "calendarFullAccess" -> "READ_CALENDAR WRITE_CALENDAR"
                "calendarWriteOnly" -> "WRITE_CALENDAR"
                "microphone",
                "speech" -> "RECORD_AUDIO"
                "phone" ->
                    "READ_PHONE_STATE READ_PHONE_NUMBERS CALL_PHONE READ_CALL_LOG WRITE_CALL_LOG ADD_VOICEMAIL USE_SIP ANSWER_PHONE_CALLS"
                "photos",
                "photosAddOnly" -> if (api >= 33) "READ_MEDIA_IMAGES" else "READ_EXTERNAL_STORAGE"
                "videos" -> if (api >= 33) "READ_MEDIA_VIDEO" else "READ_EXTERNAL_STORAGE"
                "audio",
                "mediaLibrary" -> if (api >= 33) "READ_MEDIA_AUDIO" else "READ_EXTERNAL_STORAGE"
                "sensors" -> "BODY_SENSORS"
                "sensorsAlways" -> "BODY_SENSORS_BACKGROUND"
                "sms" -> "SEND_SMS RECEIVE_SMS READ_SMS RECEIVE_WAP_PUSH RECEIVE_MMS"
                "storage" ->
                    if (api >= 33) return emptyList()
                    else if (api >= 30) "READ_EXTERNAL_STORAGE"
                    else "READ_EXTERNAL_STORAGE WRITE_EXTERNAL_STORAGE"
                "notification" -> "POST_NOTIFICATIONS"
                "accessMediaLocation" -> "ACCESS_MEDIA_LOCATION"
                "activityRecognition" -> "ACTIVITY_RECOGNITION"
                "bluetooth" -> if (api >= 31) "BLUETOOTH_CONNECT" else "BLUETOOTH"
                "bluetoothConnect",
                "bluetoothScan",
                "bluetoothAdvertise" ->
                    if (api >= 31) "BLUETOOTH_" + p.substring(9).uppercase()
                    else if (p == "bluetoothScan") "ACCESS_FINE_LOCATION" else "BLUETOOTH"
                "nearbyWifiDevices" ->
                    if (api >= 33) "NEARBY_WIFI_DEVICES" else "ACCESS_FINE_LOCATION"
                "accessLocalNetwork" -> "ACCESS_LOCAL_NETWORK"
                else -> return if (p.contains('.')) listOf(p) else emptyList()
            }
        return names.split(' ').map { "android.permission.$it" }
    }

    private fun special(a: Activity, p: String): Pair<Boolean, Intent>? {
        val pkg = android.net.Uri.parse("package:" + a.packageName)
        val manager =
            a.getSystemService(Context.NOTIFICATION_SERVICE) as android.app.NotificationManager
        return when {
            p == "ignoreBatteryOptimizations" && api >= 23 ->
                (a.getSystemService(Context.POWER_SERVICE) as android.os.PowerManager)
                    .isIgnoringBatteryOptimizations(a.packageName) to
                    Intent(
                        android.provider.Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
                        pkg,
                    )
            p == "systemAlertWindow" && api >= 23 ->
                android.provider.Settings.canDrawOverlays(a) to
                    Intent(android.provider.Settings.ACTION_MANAGE_OVERLAY_PERMISSION, pkg)
            p == "requestInstallPackages" && api >= 26 ->
                a.packageManager.canRequestPackageInstalls() to
                    Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, pkg)
            p == "manageExternalStorage" && api >= 30 ->
                android.os.Environment.isExternalStorageManager() to
                    Intent(
                        android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                        pkg,
                    )
            p == "accessNotificationPolicy" && api >= 23 ->
                manager.isNotificationPolicyAccessGranted to
                    Intent(android.provider.Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS)
            p == "scheduleExactAlarm" && api >= 31 ->
                (a.getSystemService(Context.ALARM_SERVICE) as android.app.AlarmManager)
                    .canScheduleExactAlarms() to
                    Intent(android.provider.Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, pkg)
            p == "notification" && api in 24..32 ->
                manager.areNotificationsEnabled() to
                    Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, pkg)
            else -> null
        }
    }

    private fun service(a: Activity, p: String): String {
        val enabled =
            when {
                p.startsWith("location") -> {
                    val loc =
                        a.getSystemService(Context.LOCATION_SERVICE)
                            as android.location.LocationManager
                    if (api >= 28) loc.isLocationEnabled
                    else loc.isProviderEnabled("gps") || loc.isProviderEnabled("network")
                }
                p.startsWith("bluetooth") ->
                    (a.getSystemService(Context.BLUETOOTH_SERVICE)
                            as android.bluetooth.BluetoothManager)
                        .adapter
                        ?.isEnabled == true
                p == "phone" ->
                    (a.getSystemService(Context.TELEPHONY_SERVICE)
                            as android.telephony.TelephonyManager)
                        .simState == android.telephony.TelephonyManager.SIM_STATE_READY
                else -> return "notApplicable"
            }
        return if (enabled) "enabled" else "disabled"
    }

    private fun invoke(a: Activity, r: JSONObject, done: (Any?, String?) -> Unit) {
        val op = r.getString("op")
        when (op) {
            "settings" -> {
                a.startActivity(
                    Intent(
                        android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                        android.net.Uri.parse("package:" + a.packageName),
                    )
                )
                return done(true, null)
            }
            "service" -> return done(service(a, r.getString("permission")), null)
            "rationale" ->
                return done(
                    api >= 23 &&
                        scopes(r.getString("permission")).any {
                            a.shouldShowRequestPermissionRationale(it)
                        },
                    null,
                )
        }
        val list = r.getJSONArray("permissions")
        val items = (0 until list.length()).map { list.getString(it) }
        val declared =
            a.packageManager
                .getPackageInfo(a.packageName, android.content.pm.PackageManager.GET_PERMISSIONS)
                .requestedPermissions
                ?.toSet() ?: emptySet()
        fun keys(p: String) = scopes(p).filter { declared.contains(it) }
        fun granted(s: String) =
            a.packageManager.checkPermission(s, a.packageName) ==
                android.content.pm.PackageManager.PERMISSION_GRANTED
        val history = a.getSharedPreferences("rs.maui.permission_handler", Context.MODE_PRIVATE)
        fun status(p: String): String {
            special(a, p)?.let {
                return if (it.first) "granted" else "denied"
            }
            if (
                (p == "notification" && api < 24) ||
                    (p == "scheduleExactAlarm" && api < 31) ||
                    (p == "activityRecognition" && api < 29)
            )
                return "granted"
            val names = keys(p)
            if (names.isEmpty()) return if (scopes(p).isEmpty()) "unsupported" else "invalid"
            if (names.all { granted(it) }) return "granted"
            if (p.startsWith("location") && names.any { granted(it) }) return "limited"
            if (
                api >= 34 &&
                    p in listOf("photos", "videos") &&
                    granted("android.permission.READ_MEDIA_VISUAL_USER_SELECTED")
            )
                return "limited"
            val permanent = api >= 23 && names.any {
                !granted(it) && history.getBoolean("permanent:$it", false) &&
                    !a.shouldShowRequestPermissionRationale(it)
            }
            return if (permanent) "permanentlyDenied" else "denied"
        }
        fun ask(i: Int) {
            try {
                if (i == items.size) {
                    done(JSONArray(items.map { status(it) }), null)
                    return
                }
                val p = items[i]
                if (op != "request" || status(p) in listOf("granted", "permanentlyDenied")) {
                    ask(i + 1)
                    return
                }
                val extra = special(a, p)
                if (extra != null) {
                    MauiPluginHost.launch(extra.second) { _, _ -> ask(i + 1) }
                    return
                }
                val names = keys(p).toMutableList()
                if (
                    api >= 34 &&
                        p in listOf("photos", "videos") &&
                        declared.contains("android.permission.READ_MEDIA_VISUAL_USER_SELECTED")
                )
                    names.add("android.permission.READ_MEDIA_VISUAL_USER_SELECTED")
                if (names.isEmpty()) {
                    ask(i + 1)
                    return
                }
                MauiPluginHost.requestPermissions(names.toTypedArray()) { res ->
                    if (res == null) {
                        done(null, "Permission request cancelled")
                        return@requestPermissions
                    }
                    res.forEach { (key, ok) ->
                        val permanent =
                            !ok &&
                                api >= 23 &&
                                !a.shouldShowRequestPermissionRationale(key) &&
                                history.getBoolean(key, false)
                        history.edit().putBoolean(key, !ok)
                            .putBoolean("permanent:$key", permanent).apply()
                    }
                    ask(i + 1)
                }
            } catch (e: Exception) {
                done(null, MauiPluginHost.failure(e))
            }
        }
        ask(0)
    }
}
