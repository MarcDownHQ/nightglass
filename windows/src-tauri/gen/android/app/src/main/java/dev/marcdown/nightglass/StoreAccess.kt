package dev.marcdown.nightglass

import app.tauri.plugin.JSObject

/** Purchases made in the store this app came from. The trial and other licences are the app's own (`access.rs`). */
internal interface StoreAccess {
    val owned: Boolean

    /** When the trial began in a version that kept the date here. */
    val started: Long
    fun action(operation: String): JSObject
    fun refresh()
    fun close()
}
