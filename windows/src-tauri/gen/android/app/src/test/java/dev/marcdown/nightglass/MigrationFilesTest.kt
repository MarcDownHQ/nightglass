package dev.marcdown.nightglass

import java.io.File
import java.io.IOException
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class MigrationFilesTest {
    @get:Rule val folder = TemporaryFolder()

    @Test fun onlyPortableFiles() {
        for (invalid in listOf("sources.nearby", "cache/file", "../sources.bin", "plugins/../x.wasm", "plugins/.x.wasm", "/x.wasm", "plugin-data/test.bin")) {
            assertFalse(portable(invalid))
        }
    }

    @Test fun copiesTheKeySourcesPluginsAndSettings() {
        val root = folder.newFolder()
        val files = MigrationFiles(root, folder.newFolder())
        val names = arrayOf("sources.bin", "plugins/example.wasm", "plugin-data/example.json", PREFS, "data-key")
        files.copy(names) { if (it == "data-key") ByteArray(32).inputStream() else it.byteInputStream() }
        for (name in names.dropLast(1)) assertEquals(name, File(root, name).readText())
        assertEquals(32L, File(root, "data-key").length())
    }

    @Test fun failedReadOrBadKeyLeavesTheDestinationEmpty() {
        val root = folder.newFolder()
        val files = MigrationFiles(root, folder.newFolder())
        val names = arrayOf(PREFS, "sources.bin", "data-key")
        assertThrows(IllegalArgumentException::class.java) { files.copy(names.dropLast(1).toTypedArray()) { it.byteInputStream() } }
        assertThrows(IllegalStateException::class.java) { files.copy(names) { it.byteInputStream() } }
        assertThrows(IOException::class.java) {
            files.copy(names) { if (it == "data-key") throw IOException() else it.byteInputStream() }
        }
        assertTrue(root.list()!!.isEmpty())
    }

    @Test fun cleansAbandonedStagingAndRejectsUnreadableDirectories() {
        val root = folder.newFolder()
        val work = folder.newFolder()
        val stage = File(work, "migration-staging").apply { mkdir() }
        File(stage, "data-key").writeBytes(ByteArray(32))
        MigrationFiles(root, work).resume()
        assertFalse(stage.exists())
        val plugins = File(root, "plugins")
        assertTrue(plugins.entriesIfPresent().isEmpty())
        plugins.createNewFile()
        assertThrows(IllegalStateException::class.java) { plugins.entriesIfPresent() }
    }

    @Test fun resumesOnlyTheRemainingFilesWithoutReplacingExistingOnes() {
        val root = folder.newFolder()
        val work = folder.newFolder()
        File(root, "data-key").writeBytes(ByteArray(32))
        val pending = File(work, "migration-ready").apply { mkdir() }
        File(pending, "sources.bin").writeText("incoming")
        File(pending, PREFS).writeText("{}")
        val sources = File(root, "sources.bin").apply { writeText("existing") }
        val files = MigrationFiles(root, work)
        assertThrows(IllegalStateException::class.java) { files.resume() }
        assertEquals("existing", sources.readText())
        assertFalse(File(root, PREFS).exists())
        sources.delete()
        files.resume()
        files.resume()
        assertEquals("incoming", sources.readText())
        assertFalse(pending.exists())
    }
}
