package dev.ingenious.android.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import dev.ingenious.core.Pairing
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.json.Json

/**
 * Keeps the pairing, device token included, encrypted with an AES-GCM key
 * that lives in the Android Keystore and never leaves it (#586).
 */
class PairingStore(context: Context) {
    private val preferences = context.getSharedPreferences("pairing", Context.MODE_PRIVATE)
    private val state = MutableStateFlow(read())

    /** The current pairing, or null before pairing and after forgetting it. */
    val pairing: StateFlow<Pairing?> = state

    /** Stores [pairing]; false when the Keystore refused. */
    fun save(pairing: Pairing): Boolean {
        val sealed = runCatching { seal(Json.encodeToString(Pairing.serializer(), pairing).toByteArray()) }
            .getOrNull() ?: return false
        preferences.edit().putString(KEY, sealed).apply()
        state.value = pairing
        return true
    }

    fun clear() {
        preferences.edit().remove(KEY).apply()
        state.value = null
    }

    private fun read(): Pairing? {
        val sealed = preferences.getString(KEY, null) ?: return null
        return runCatching {
            Json.decodeFromString(Pairing.serializer(), String(open(sealed)))
        }.getOrNull()
    }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    private fun seal(plain: ByteArray): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val encrypted = cipher.doFinal(plain)
        return encode(cipher.iv) + ":" + encode(encrypted)
    }

    private fun open(sealed: String): ByteArray {
        val (iv, encrypted) = sealed.split(':').map { Base64.decode(it, Base64.NO_WRAP) }
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, iv))
        return cipher.doFinal(encrypted)
    }

    private fun encode(bytes: ByteArray) = Base64.encodeToString(bytes, Base64.NO_WRAP)

    private companion object {
        const val KEY = "sealed"
        const val KEYSTORE = "AndroidKeyStore"
        const val ALIAS = "ingenious.pairing"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
    }
}
