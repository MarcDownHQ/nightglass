package dev.marcdown.nightglass

import app.tauri.plugin.JSObject

internal interface StoreAccess {
    val allowed: Boolean
    fun action(operation: String): JSObject
    fun refresh()
    fun close()
}
