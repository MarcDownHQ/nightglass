package dev.marcdown.nightglass

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.ParcelFileDescriptor
import app.tauri.annotation.InvokeArg
import app.tauri.plugin.JSObject
import java.io.File

private const val OLD = "com.marcdownhq.nightglass"
private const val NEW = "dev.marcdown.nightglass"
private val endpoint = Uri.parse("content://$OLD.migration")

class MigrationProvider : ContentProvider() {
    override fun onCreate() = true

    private fun root(): File {
        val app = requireNotNull(context)
        val pm = app.packageManager
        if (app.packageName != OLD || callingPackage != NEW ||
            pm.checkSignatures(Binder.getCallingUid(), app.applicationInfo.uid) != PackageManager.SIGNATURE_MATCH
        ) throw SecurityException()
        return app.dataDir
    }

    override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
        val root = root()
        val files = mutableListOf("sources.bin", "data-key", PREFS)
        for (dir in listOf("plugins", "plugin-data")) {
            File(root, dir).entriesIfPresent().forEach { files.add("$dir/$it") }
        }
        val names = files.filter { portable(it) && File(root, it).isFile }
        return Bundle().apply { putStringArray("files", names.toTypedArray()) }
    }

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val file = File(root().canonicalFile, requireNotNull(uri.lastPathSegment).also { require(portable(it)) })
        require(mode == "r" && file.canonicalFile == file.absoluteFile)
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun getType(uri: Uri) = null
    override fun query(uri: Uri, columns: Array<out String>?, where: String?, args: Array<out String>?, sort: String?) = null
    override fun insert(uri: Uri, values: ContentValues?) = null
    override fun delete(uri: Uri, where: String?, args: Array<out String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, where: String?, args: Array<out String>?) = 0
}

@InvokeArg
class MigrationArgs {
    lateinit var operation: String
    lateinit var prefs: String
}

@Synchronized
internal fun migrate(app: Context, args: MigrationArgs): JSObject {
    val root = app.dataDir
    val prefs = File(root, PREFS)
    if (app.packageName == OLD) {
        if (args.operation == "prepare") {
            val tmp = File(root, "$PREFS.tmp")
            tmp.writeText(args.prefs)
            check(tmp.renameTo(prefs))
        }
        return JSObject().put("legacy", true)
    }
    val done = File(app.noBackupFilesDir, "migration-done")
    if (args.operation == "finish") {
        done.createNewFile()
        if (prefs.exists()) check(prefs.delete())
        return JSObject()
    }
    if (done.exists()) return JSObject()
    val files = MigrationFiles(root, app.noBackupFilesDir)
    files.resume()
    if (prefs.isFile) return JSObject().put("prefs", prefs.readText())
    val pm = app.packageManager
    if (File(root, "sources.bin").exists() || File(root, "data-key").exists() ||
        File(root, "plugins").entriesIfPresent().isNotEmpty() || File(root, "plugin-data").entriesIfPresent().isNotEmpty() ||
        pm.resolveContentProvider(endpoint.authority!!, 0)?.packageName != OLD ||
        pm.checkSignatures(OLD, NEW) != PackageManager.SIGNATURE_MATCH
    ) return JSObject()

    val resolver = app.contentResolver
    val names = requireNotNull(resolver.call(endpoint, "files", null, null)?.getStringArray("files"))
    if (PREFS !in names) return JSObject()
    if (args.operation != "copy") return JSObject().put("available", true)

    files.copy(names) { name ->
        val uri = endpoint.buildUpon().appendPath(name).build()
        requireNotNull(resolver.openInputStream(uri))
    }
    return JSObject().put("prefs", prefs.readText())
}
