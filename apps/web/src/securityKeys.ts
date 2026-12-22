/** Security keys and passkeys that unlock contacts, through the WebAuthn PRF extension. */

import { inApp } from "@web/shell";

interface Parser {
  parseCreationOptionsFromJSON(options: unknown): PublicKeyCredentialCreationOptions;
  parseRequestOptionsFromJSON(options: unknown): PublicKeyCredentialRequestOptions;
}

const parser = () =>
  (window as { PublicKeyCredential?: Parser }).PublicKeyCredential as Parser | undefined;

/** An address without a name, such as `127.0.0.1`, cannot have security keys, and an app has none. */
export const hasSecurityKeys = () =>
  !inApp &&
  Boolean(parser()?.parseCreationOptionsFromJSON) &&
  !/^[\d.]+$|:/.test(window.location.hostname);

const encode = (buffer: ArrayBuffer) =>
  btoa(String.fromCharCode(...new Uint8Array(buffer)))
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");

interface Extensions {
  prf?: { enabled?: boolean; results?: { first: ArrayBuffer } };
}

/** `credential.toJSON()` leaves out the secret of the PRF extension in some browsers. */
function toJson(credential: Credential | null) {
  if (!credential) throw Error("No Security Key Answered");
  const key = credential as PublicKeyCredential;
  const { prf } = key.getClientExtensionResults() as Extensions;
  return {
    id: key.id,
    rawId: encode(key.rawId),
    type: key.type,
    response: {},
    clientExtensionResults: {
      prf: prf && {
        enabled: prf.enabled,
        results: prf.results && { first: encode(prf.results.first) },
      },
    },
  };
}

async function ask(question: () => Promise<Credential | null> | undefined) {
  try {
    return toJson((await question()) ?? null);
  } catch (reason) {
    const name = reason instanceof Error ? reason.name : "";
    if (name === "InvalidStateError")
      throw Error("This Security Key Already Unlocks Your Contacts");
    if (name === "NotAllowedError") throw Error("The Security Key Did Not Answer. Try Again.");
    throw Error("This Browser Cannot Use That Security Key");
  }
}

export const createCredential = (options: string) =>
  ask(() => {
    const publicKey = parser()?.parseCreationOptionsFromJSON(JSON.parse(options));
    return navigator.credentials.create({ publicKey });
  });

export const readCredential = (options: string) =>
  ask(() => {
    const publicKey = parser()?.parseRequestOptionsFromJSON(JSON.parse(options));
    return navigator.credentials.get({ publicKey });
  });
