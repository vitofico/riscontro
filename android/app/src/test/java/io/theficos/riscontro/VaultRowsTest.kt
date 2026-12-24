package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class VaultRowsTest {
    @Test fun multiChunkPayloadIsCompleteAndContiguous() {
        val iv = ByteArray(12)
        val first = VaultRow(0, iv, ByteArray(256 * 1024) { 1 })
        val second = VaultRow(1, iv, byteArrayOf(2, 3))
        assertArrayEquals(first.ciphertext + second.ciphertext, joinRows(listOf(first, second)))
        for (broken in listOf(
            listOf(second), listOf(first, second.copy(slot = 2)),
            listOf(first.copy(ciphertext = byteArrayOf(1)), second),
            listOf(first, second.copy(iv = byteArrayOf(3))),
            listOf(first, second.copy(ciphertext = byteArrayOf()))
        )) assertThrows(IllegalArgumentException::class.java) { joinRows(broken) }
    }
}
