package dev.marcdown.nightglass

import java.io.File
import java.io.InputStream

internal const val PREFS = "migration-prefs.json"

internal fun File.entriesIfPresent(): Array<String> = if (exists()) checkNotNull(list()) else emptyArray()

internal fun portable(name: String): Boolean {
    if (name in setOf("sources.bin", "data-key", PREFS)) return true
    val parts = name.split('/')
    return parts.size == 2 && !parts[1].startsWith('.') &&
        (parts[0] == "plugins" && parts[1].endsWith(".wasm") ||
            parts[0] == "plugin-data" && parts[1].endsWith(".json"))
}

internal class MigrationFiles(private val root: File, private val work: File) {
    private val stage = File(work, "migration-staging")
    private val pending = File(work, "migration-ready")

    fun copy(names: Array<String>, open: (String) -> InputStream) {
        require(PREFS in names && names.all(::portable))
        require("sources.bin" !in names || "data-key" in names)
        check(stage.deleteRecursively())
        try {
            for (name in names) {
                val dest = File(stage, name)
                dest.parentFile!!.mkdirs()
                open(name).use { input -> dest.outputStream().use { input.copyTo(it) } }
            }
            if ("data-key" in names) check(File(stage, "data-key").length() == 32L)
            check(stage.renameTo(pending))
        } finally {
            stage.deleteRecursively()
        }
        resume()
    }

    fun resume() {
        check(stage.deleteRecursively())
        if (!pending.exists()) return
        val files = pending.walkTopDown().onFail { _, error -> throw error }.filter { it.isFile }.toList()
        for (file in files.sortedBy { when (it.name) {
            "data-key" -> 0
            PREFS -> 2
            else -> 1
        } }) {
            val name = file.relativeTo(pending).path
            require(portable(name))
            val dest = File(root, name)
            dest.parentFile!!.mkdirs()
            check(!dest.exists() && file.renameTo(dest))
        }
        check(pending.deleteRecursively())
    }
}
