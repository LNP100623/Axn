package com.Hyper.Axn

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import com.Hyper.Axn.ui.AppRoot
import com.Hyper.Axn.ui.HyperAxnTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            val app = remember { AppState(applicationContext) }
            HyperAxnTheme(app.appearance) {
                LaunchedEffect(Unit) { app.refresh() }
                AppRoot(app)
            }
        }
    }
}
