package com.marcdownhq.nightglass

import android.graphics.Color
import android.os.Bundle
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  private external fun initTls(context: android.content.Context)

  override fun onCreate(savedInstanceState: Bundle?) {
    // Load the native library before Wry starts the Rust application.
    System.loadLibrary("nightglass_lib")
    initTls(applicationContext)
    // The page is dark whatever the system theme: the bars' icons stay light.
    enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
    super.onCreate(savedInstanceState)
  }
}
