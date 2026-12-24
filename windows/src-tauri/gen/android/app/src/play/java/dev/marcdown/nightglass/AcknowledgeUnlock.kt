package dev.marcdown.nightglass

import android.content.Context
import androidx.work.*
import com.android.billingclient.api.*
import com.android.billingclient.api.BillingClient.BillingResponseCode
import java.security.MessageDigest
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

internal fun acknowledgementSettled(querySucceeded: Boolean, stillUnacknowledged: Boolean) =
    querySucceeded && !stillUnacknowledged

internal fun acknowledgeUnlock(context: Context, token: String) {
    val request = OneTimeWorkRequestBuilder<AcknowledgeUnlock>()
        .setInputData(workDataOf("token" to token))
        .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
        .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 15, TimeUnit.SECONDS)
        .build()
    val id = MessageDigest.getInstance("SHA-256").digest(token.toByteArray()).joinToString("") { "%02x".format(it) }
    WorkManager.getInstance(context).enqueueUniqueWork("$UNLOCK-$id", ExistingWorkPolicy.KEEP, request)
}

class AcknowledgeUnlock(context: Context, parameters: WorkerParameters) : Worker(context, parameters) {
    override fun doWork(): Result {
        val token = inputData.getString("token") ?: return Result.failure()
        val done = CountDownLatch(1)
        var outcome = Result.retry()
        val client = BillingClient.newBuilder(applicationContext)
            .enablePendingPurchases(PendingPurchasesParams.newBuilder().enableOneTimeProducts().build())
            .setListener { _, _ -> }
            .build()
        try {
            client.startConnection(object : BillingClientStateListener {
                override fun onBillingSetupFinished(result: BillingResult) {
                    if (result.responseCode != BillingResponseCode.OK || isStopped) {
                        done.countDown()
                        return
                    }
                    val params = AcknowledgePurchaseParams.newBuilder().setPurchaseToken(token).build()
                    client.acknowledgePurchase(params) { response ->
                        if (response.responseCode == BillingResponseCode.ITEM_NOT_OWNED && !isStopped) {
                            val query = QueryPurchasesParams.newBuilder().setProductType(BillingClient.ProductType.INAPP).build()
                            client.queryPurchasesAsync(query) { result, purchases ->
                                val outstanding = purchases.any {
                                    it.purchaseToken == token && it.purchaseState == Purchase.PurchaseState.PURCHASED && !it.isAcknowledged
                                }
                                if (acknowledgementSettled(result.responseCode == BillingResponseCode.OK, outstanding)) {
                                    outcome = Result.success()
                                }
                                done.countDown()
                            }
                        } else {
                            if (response.responseCode == BillingResponseCode.OK) outcome = Result.success()
                            done.countDown()
                        }
                    }
                }

                override fun onBillingServiceDisconnected() = done.countDown()
            })
            return if (done.await(45, TimeUnit.SECONDS)) outcome else Result.retry()
        } finally {
            client.endConnection()
        }
    }
}
