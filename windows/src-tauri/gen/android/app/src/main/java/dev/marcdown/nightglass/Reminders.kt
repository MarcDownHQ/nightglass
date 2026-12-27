package dev.marcdown.nightglass

import android.annotation.SuppressLint
import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import org.json.JSONArray
import org.json.JSONObject

internal const val REMINDER_WINDOW = 10 * 60_000L

/** Times in milliseconds since 1970. */
internal data class Upcoming(val id: Int, val title: String, val body: String, val at: Long, val until: Long, val told: Boolean = false) {
    /** From Android 12 an alarm takes ten minutes or more to come, unless the user lets the app be exact: better early than late. */
    fun opens(exact: Boolean): Long = if (exact) at else at - REMINDER_WINDOW

    fun isDue(now: Long, exact: Boolean): Boolean = !told && now >= opens(exact) && now < until
}

/** `next` in place of `held`, without telling again what was told. */
internal fun replaced(held: List<Upcoming>, next: List<Upcoming>): List<Upcoming> {
    val told = held.filter { it.told }.map { it.id }.toSet()
    return next.sortedBy { it.at }.take(60).map { it.copy(told = it.id in told) }
}

/**
 * Programme reminders, left with Android: it suspends the page behind other apps.
 * tauri-plugin-notification 2.8.0 does not store what it schedules, so nothing could be withdrawn nor come back after a restart.
 */
internal class Reminders(private val context: Context) {
    private val alarms = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
    private val prefs = context.getSharedPreferences("reminders", Context.MODE_PRIVATE)
    private val exact get() = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms()

    /** These, and no other. */
    fun hold(next: List<Upcoming>) = synchronized(LOCK) {
        val held = read()
        val kept = replaced(held, next)
        for (gone in held.filter { old -> kept.none { it.id == old.id } }) {
            disarm(gone.id)
            NotificationManagerCompat.from(context).cancel(TAG, gone.id)
        }
        write(kept)
        kept.filterNot { it.told }.forEach(::arm)
    }

    fun rearm() = synchronized(LOCK) { read().filterNot { it.told }.forEach(::arm) }

    /** The page in view has its own banner. */
    @SuppressLint("MissingPermission")
    fun tellDue() = synchronized(LOCK) {
        if (inView) return@synchronized
        val held = read()
        val due = held.filter { it.isDue(System.currentTimeMillis(), exact) }
        if (due.isEmpty()) return@synchronized
        for (reminder in due) {
            disarm(reminder.id)
            NotificationManagerCompat.from(context).notify(TAG, reminder.id, notification(reminder))
        }
        write(held.map { if (it in due) it.copy(told = true) else it })
    }

    private fun notification(reminder: Upcoming) = NotificationCompat.Builder(context, CHANNEL)
        .setSmallIcon(R.drawable.ic_reminder)
        .setContentTitle(reminder.title)
        .setContentText(reminder.body)
        .setCategory(NotificationCompat.CATEGORY_REMINDER)
        .setPriority(NotificationCompat.PRIORITY_HIGH)
        .setAutoCancel(true)
        .setContentIntent(
            context.packageManager.getLaunchIntentForPackage(context.packageName)?.let {
                PendingIntent.getActivity(context, 0, it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            })
        .build()

    private fun arm(reminder: Upcoming) {
        if (System.currentTimeMillis() >= reminder.until) return
        val from = reminder.opens(exact)
        if (exact) return alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, from, alarm(reminder.id, IN_TIME))
        alarms.setWindow(AlarmManager.RTC_WAKEUP, from, REMINDER_WINDOW, alarm(reminder.id, IN_TIME))
        // Later than the window at times, but it also comes to a phone left idle on a table.
        alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, from, alarm(reminder.id, WHILE_IDLE))
    }

    private fun disarm(id: Int) {
        for (action in listOf(IN_TIME, WHILE_IDLE)) alarms.cancel(alarm(id, action))
    }

    private fun alarm(id: Int, action: String): PendingIntent {
        val intent = Intent(context, ReminderReceiver::class.java).setAction(action).setData(Uri.parse("reminder:$id"))
        return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    private fun read(): List<Upcoming> = try {
        val list = JSONArray(prefs.getString(HELD, "[]"))
        List(list.length()) { i ->
            list.getJSONObject(i).run {
                Upcoming(getInt("id"), getString("title"), getString("body"), getLong("at"), getLong("until"), getBoolean("told"))
            }
        }
    } catch (_: org.json.JSONException) {
        emptyList()
    }

    private fun write(list: List<Upcoming>) {
        val json = JSONArray(list.map {
            JSONObject().put("id", it.id).put("title", it.title).put("body", it.body).put("at", it.at).put("until", it.until).put("told", it.told)
        })
        prefs.edit().putString(HELD, json.toString()).apply()
    }

    companion object {
        /** Also in reminderAlerts.ts, which names it in the app's language. */
        private const val CHANNEL = "reminders"
        private const val TAG = "reminder"
        private const val HELD = "held"
        private const val IN_TIME = "dev.marcdown.nightglass.REMIND"
        private const val WHILE_IDLE = "dev.marcdown.nightglass.REMIND_IDLE"
        private val LOCK = Any()

        @Volatile
        var inView = false
    }
}

class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val reminders = Reminders(context.applicationContext)
        when (intent.action) {
            Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED -> reminders.rearm()
            else -> reminders.tellDue()
        }
    }
}
