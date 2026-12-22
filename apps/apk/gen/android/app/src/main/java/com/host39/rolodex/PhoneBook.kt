package com.host39.rolodex

import android.accounts.Account
import android.accounts.AccountManager
import android.content.ContentProviderOperation
import android.content.ContentValues
import android.content.Context
import android.provider.ContactsContract
import android.provider.ContactsContract.CommonDataKinds.Phone
import android.provider.ContactsContract.CommonDataKinds.Photo
import android.provider.ContactsContract.CommonDataKinds.StructuredName
import android.provider.ContactsContract.Data
import android.provider.ContactsContract.RawContacts
import android.net.Uri

/**
 * The entries of Rolodex among the phone's own contacts. They belong to an account that nothing
 * syncs, and entries of other accounts are never read or changed.
 */
class PhoneBook(context: Context) {
  private val accounts = AccountManager.get(context)
  private val contacts = context.contentResolver
  private val account = Account(context.getString(R.string.app_name), TYPE)

  /** What each entry was written from. */
  fun list(): Map<String, String> {
    val entries = mutableMapOf<String, String>()
    val columns = arrayOf(RawContacts.SOURCE_ID, RawContacts.SYNC1)
    contacts.query(own(RawContacts.CONTENT_URI), columns, null, null, null)?.use {
      while (it.moveToNext()) entries[it.getString(0)] = it.getString(1).orEmpty()
    }
    return entries
  }

  fun write(id: String, source: String, name: String, numbers: List<String>, photo: ByteArray?) {
    if (accounts.getAccountsByType(TYPE).isEmpty()) {
      accounts.addAccountExplicitly(account, null, null)
      // Contact apps hide entries without a group unless the account says otherwise.
      val shown =
        ContentValues().apply {
          put(ContactsContract.Settings.ACCOUNT_NAME, account.name)
          put(ContactsContract.Settings.ACCOUNT_TYPE, account.type)
          put(ContactsContract.Settings.UNGROUPED_VISIBLE, 1)
        }
      contacts.insert(own(ContactsContract.Settings.CONTENT_URI), shown)
    }
    val entry = find(id)
    val steps = ArrayList<ContentProviderOperation>()
    if (entry == null)
      steps +=
        ContentProviderOperation.newInsert(own(RawContacts.CONTENT_URI))
          .withValue(RawContacts.SOURCE_ID, id)
          .withValue(RawContacts.SYNC1, source)
          .withValue(RawContacts.RAW_CONTACT_IS_READ_ONLY, 1)
          .build()
    else {
      steps +=
        ContentProviderOperation.newUpdate(own(RawContacts.CONTENT_URI))
          .withSelection("${RawContacts._ID} = ?", arrayOf("$entry"))
          .withValue(RawContacts.SYNC1, source)
          .build()
      steps +=
        ContentProviderOperation.newDelete(own(Data.CONTENT_URI))
          .withSelection("${Data.RAW_CONTACT_ID} = ?", arrayOf("$entry"))
          .build()
    }
    fun add(type: String, column: String, value: Any) {
      val step =
        ContentProviderOperation.newInsert(own(Data.CONTENT_URI))
          .withValue(Data.MIMETYPE, type)
          .withValue(column, value)
      steps +=
        if (entry == null) step.withValueBackReference(Data.RAW_CONTACT_ID, 0).build()
        else step.withValue(Data.RAW_CONTACT_ID, entry).build()
    }
    add(StructuredName.CONTENT_ITEM_TYPE, StructuredName.DISPLAY_NAME, name)
    for (number in numbers) add(Phone.CONTENT_ITEM_TYPE, Phone.NUMBER, number)
    if (photo != null) add(Photo.CONTENT_ITEM_TYPE, Photo.PHOTO, photo)
    contacts.applyBatch(ContactsContract.AUTHORITY, steps)
  }

  fun remove(id: String) {
    contacts.delete(own(RawContacts.CONTENT_URI), "${RawContacts.SOURCE_ID} = ?", arrayOf(id))
  }

  /** The phone deletes the entries of an account that is gone. */
  fun clear() {
    accounts.removeAccountExplicitly(account)
  }

  private fun find(id: String): Long? {
    val columns = arrayOf(RawContacts._ID)
    val chosen = "${RawContacts.SOURCE_ID} = ?"
    return contacts.query(own(RawContacts.CONTENT_URI), columns, chosen, arrayOf(id), null)?.use {
      if (it.moveToFirst()) it.getLong(0) else null
    }
  }

  /** Limits a request to the account, and deletes at once instead of marking for a server. */
  private fun own(address: Uri): Uri =
    address
      .buildUpon()
      .appendQueryParameter(ContactsContract.CALLER_IS_SYNCADAPTER, "true")
      .appendQueryParameter(RawContacts.ACCOUNT_NAME, account.name)
      .appendQueryParameter(RawContacts.ACCOUNT_TYPE, account.type)
      .build()

  private companion object {
    const val TYPE = "com.host39.rolodex"
  }
}
