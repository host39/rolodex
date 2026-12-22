package com.host39.rolodex

import android.accounts.AbstractAccountAuthenticator
import android.accounts.Account
import android.accounts.AccountAuthenticatorResponse
import android.accounts.AccountManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.IBinder

/** Android keeps contacts of an account only while an app stands for its type. It has no sign-in. */
class AccountService : Service() {
  override fun onBind(intent: Intent): IBinder = Authenticator(this).iBinder

  private class Authenticator(context: Context) : AbstractAccountAuthenticator(context) {
    private val nothing =
      Bundle().apply {
        putInt(AccountManager.KEY_ERROR_CODE, AccountManager.ERROR_CODE_UNSUPPORTED_OPERATION)
        putString(AccountManager.KEY_ERROR_MESSAGE, "Sign In Inside Rolodex")
      }

    override fun addAccount(
      response: AccountAuthenticatorResponse,
      accountType: String,
      authTokenType: String?,
      requiredFeatures: Array<String>?,
      options: Bundle?,
    ) = nothing

    override fun confirmCredentials(
      response: AccountAuthenticatorResponse,
      account: Account,
      options: Bundle?,
    ) = nothing

    override fun editProperties(response: AccountAuthenticatorResponse, accountType: String) =
      nothing

    override fun getAuthToken(
      response: AccountAuthenticatorResponse,
      account: Account,
      authTokenType: String,
      options: Bundle?,
    ) = nothing

    override fun getAuthTokenLabel(authTokenType: String) = null

    override fun hasFeatures(
      response: AccountAuthenticatorResponse,
      account: Account,
      features: Array<String>,
    ) = nothing

    override fun updateCredentials(
      response: AccountAuthenticatorResponse,
      account: Account,
      authTokenType: String?,
      options: Bundle?,
    ) = nothing
  }
}
