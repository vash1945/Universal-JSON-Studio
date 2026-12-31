package expo.modules.ujsengine

import android.content.Intent
import android.net.Uri
import expo.modules.kotlin.Promise
import expo.modules.kotlin.exception.CodedException
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition

private const val CREATE_REQUEST = 4711

object Native {
  init {
    System.loadLibrary("ujs_android")
  }

  external fun scanFd(fd: Int, lines: Boolean): String
  external fun copyFd(src: Int, dst: Int, lines: Boolean): String
}

class UjsEngineModule : Module() {
  private var pending: Promise? = null

  private fun detach(uri: String, mode: String): Int {
    val resolver = appContext.reactContext?.contentResolver
      ?: throw CodedException("Context tidak tersedia")
    return resolver.openFileDescriptor(Uri.parse(uri), mode)?.detachFd()
      ?: throw CodedException("Tidak bisa membuka file")
  }

  override fun definition() = ModuleDefinition {
    Name("UjsEngine")

    AsyncFunction("scan") { uri: String, lines: Boolean ->
      Native.scanFd(detach(uri, "r"), lines)
    }

    AsyncFunction("copy") { src: String, dst: String, lines: Boolean ->
      // "rw" tidak memotong isi saat dibuka; pemotongan dilakukan di Rust.
      Native.copyFd(detach(src, "r"), detach(dst, "rw"), lines)
    }

    AsyncFunction("createDocument") { name: String, promise: Promise ->
      val activity = appContext.currentActivity ?: throw CodedException("Activity tidak tersedia")
      if (pending != null) throw CodedException("Dialog simpan masih terbuka")
      val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        type = "application/octet-stream"
        putExtra(Intent.EXTRA_TITLE, name)
      }
      pending = promise
      activity.startActivityForResult(intent, CREATE_REQUEST)
    }

    OnActivityResult { _, payload ->
      if (payload.requestCode == CREATE_REQUEST) {
        pending?.resolve(payload.data?.data?.toString())
        pending = null
      }
    }
  }
}
