package dev.marcdown.nightglass

import android.app.Activity
import android.os.Handler
import android.os.Looper
import android.util.Base64
import app.tauri.plugin.JSObject
import com.android.billingclient.api.*
import com.android.billingclient.api.BillingClient.BillingResponseCode
import com.android.billingclient.api.BillingClient.ProductType
import java.security.KeyFactory
import java.security.spec.X509EncodedKeySpec

internal fun storeAccess(activity: Activity, changed: () -> Unit): StoreAccess = PlayAccess(activity, changed)

private class PlayAccess(private val activity: Activity, private val changed: () -> Unit) : StoreAccess {
    private val prefs = activity.getSharedPreferences("play_access", Activity.MODE_PRIVATE)
    private var license = PlaybackLicense(prefs.getLong("started", 0), prefs.getBoolean("owned", false))
    private val main = Handler(Looper.getMainLooper())
    private var closed = false
    private var generation = 0
    private var connecting = false
    private var pending = false
    private var buying = false
    private var status = "checking"
    private var product: ProductDetails? = null
    private val offer get() = product?.oneTimePurchaseOfferDetails
    private val publicKey by lazy {
        val encoded = activity.resources.openRawResource(R.raw.play_licensing).use { it.readBytes() }
        KeyFactory.getInstance("RSA").generatePublic(X509EncodedKeySpec(Base64.decode(encoded, Base64.DEFAULT)))
    }

    private val client: BillingClient = BillingClient.newBuilder(activity)
        .enablePendingPurchases(PendingPurchasesParams.newBuilder().enableOneTimeProducts().build())
        .enableAutoServiceReconnection()
        .setListener { result, purchases ->
            onMain {
                buying = false
                when (result.responseCode) {
                    BillingResponseCode.OK -> {
                        val received = purchases.orEmpty().filter(::matches)
                        if (received.isEmpty()) refresh() else reconcile(received, ++generation)
                    }
                    BillingResponseCode.ITEM_ALREADY_OWNED -> refresh()
                    BillingResponseCode.USER_CANCELED -> update("ready")
                    else -> update("error")
                }
            }
        }.build()

    private fun onMain(action: () -> Unit) {
        main.post { if (!closed) action() }
    }

    override val allowed get() = !closed && license.allowed(System.currentTimeMillis())

    private val expiry = Runnable { update(status) }
    private val retry = Runnable { refresh() }

    private fun update(next: String) {
        status = next
        main.removeCallbacks(expiry)
        val now = System.currentTimeMillis()
        if (!license.owned && license.started > 0 && now < license.started + WEEK) {
            main.postDelayed(expiry, minOf(60_000L, license.started + WEEK - now))
        }
        if (next == "error") {
            main.removeCallbacks(retry)
            main.postDelayed(retry, 30_000)
        }
        changed()
    }

    private fun save(value: PlaybackLicense) {
        if (license == value) return
        license = value
        prefs.edit().putLong("started", value.started).putBoolean("owned", value.owned).apply()
    }

    override fun action(operation: String): JSObject {
        check(!closed)
        when (operation) {
            "trial" -> {
                save(license.start(System.currentTimeMillis()))
                update(status)
            }
            "buy" -> buy()
            "restore" -> refresh()
            "status" -> Unit
            else -> error("Unknown store action")
        }
        return JSObject().apply {
            put("access", license.state(System.currentTimeMillis()))
            put("ends", license.started + WEEK)
            put("price", offer?.formattedPrice)
            put("status", when {
                status == "checking" || status == "error" -> status
                pending -> "pending"
                buying -> "buying"
                else -> status
            })
        }
    }

    override fun refresh() {
        if (closed || connecting) return
        main.removeCallbacks(retry)
        generation++
        update("checking")
        if (client.isReady) {
            query()
            return
        }
        connecting = true
        client.startConnection(object : BillingClientStateListener {
            override fun onBillingSetupFinished(result: BillingResult) = onMain {
                connecting = false
                if (result.responseCode == BillingResponseCode.OK) query() else update("error")
            }

            override fun onBillingServiceDisconnected() = onMain {
                connecting = false
                generation++
                update("error")
            }
        })
    }

    private fun query() {
        val current = generation
        val params = QueryPurchasesParams.newBuilder().setProductType(ProductType.INAPP).build()
        client.queryPurchasesAsync(params) { result, purchases ->
            onMain {
                if (current != generation) return@onMain
                if (result.responseCode != BillingResponseCode.OK) {
                    update("error")
                    return@onMain
                }
                reconcile(purchases.filter(::matches), current)
            }
        }
    }

    private fun matches(purchase: Purchase): Boolean =
        purchase.packageName == activity.packageName && purchase.productsList.any { it.productId == UNLOCK }

    private fun reconcile(matching: List<Purchase>, current: Int) {
        val paid = matching.firstOrNull { it.purchaseState == Purchase.PurchaseState.PURCHASED && !it.isSuspended }
        pending = paid == null && matching.any { it.purchaseState == Purchase.PurchaseState.PENDING }
        if (paid != null && !runCatching {
            signedReceipt(publicKey, paid.originalJson, Base64.decode(paid.signature, Base64.DEFAULT))
        }.getOrDefault(false)) {
            save(license.copy(owned = false))
            update("error")
            return
        }
        save(license.copy(owned = paid != null))
        if (paid != null) {
            buying = false
            if (!paid.isAcknowledged) acknowledgeUnlock(activity.applicationContext, paid.purchaseToken)
            update("ready")
        } else {
            if (pending) buying = false
            product = null
            update("checking")
            loadPrice(current)
        }
    }

    private fun loadPrice(current: Int) {
        val item = QueryProductDetailsParams.Product.newBuilder().setProductId(UNLOCK).setProductType(ProductType.INAPP).build()
        val params = QueryProductDetailsParams.newBuilder().setProductList(listOf(item)).build()
        client.queryProductDetailsAsync(params) { result, response ->
            onMain {
                if (current != generation) return@onMain
                if (result.responseCode == BillingResponseCode.OK) {
                    product = response.productDetailsList.singleOrNull { it.productId == UNLOCK }
                }
                update(if (offer == null) "unavailable" else "ready")
            }
        }
    }

    private fun buy() {
        if (license.owned || pending || buying || status != "ready") return
        val details = product ?: return
        val item = BillingFlowParams.ProductDetailsParams.newBuilder().setProductDetails(details)
        offer?.offerToken?.takeIf { it.isNotBlank() }?.let { item.setOfferToken(it) }
        val params = BillingFlowParams.newBuilder().setProductDetailsParamsList(listOf(item.build())).build()
        buying = true
        val result = client.launchBillingFlow(activity, params)
        if (result.responseCode != BillingResponseCode.OK) {
            buying = false
            if (result.responseCode == BillingResponseCode.ITEM_ALREADY_OWNED) refresh() else update("error")
        }
    }

    override fun close() {
        closed = true
        main.removeCallbacksAndMessages(null)
        client.endConnection()
    }
}
