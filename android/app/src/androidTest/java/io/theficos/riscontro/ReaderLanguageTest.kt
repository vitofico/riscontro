package io.theficos.riscontro

import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.compose.setContent
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.window.Dialog
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ReaderLanguageTest {
    @Test fun readerLocaleKeepsPermissionLauncherAndTranslatesDialogs() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            for ((language, expected) in mapOf("it" to "Aspetto", "es" to "Apariencia", "en" to "Appearance",
                "fr" to "Apparence", "de" to "Darstellung")) {
                val shown = CountDownLatch(1)
                var ownerFound = false
                var label = ""
                scenario.onActivity { activity ->
                    activity.setContent {
                        ReaderLanguage(language) {
                            val owner = LocalActivityResultRegistryOwner.current
                            Dialog(onDismissRequest = {}) {
                                val translated = tr(R.string.appearance)
                                SideEffect {
                                    ownerFound = owner === activity
                                    label = translated
                                    shown.countDown()
                                }
                            }
                        }
                    }
                }
                assertTrue(shown.await(10, TimeUnit.SECONDS))
                assertTrue(ownerFound)
                assertEquals(expected, label)
            }
        }
    }
}
