# Warpbound pilot email

The game Worker owns outbound email. The separate Universea admin Worker reads
status from their shared D1 database; **it does not need the Resend API key**.
Preserve the existing game login flow: neither verification nor subscribing is
required to play.

## What gets sent

1. New accounts can receive one localized welcome email with a verification link.
2. Successful verification queues one localized confirmation email.
3. A weekly digest is only eligible for verified pilots who explicitly opted in.
   Signing up or verifying an address does not automatically opt a pilot in.
   Players can turn off the digest in their account settings or from a digest link.

Existing pilot records are not bulk-enrolled or sent a retroactive welcome email.
Players may initiate verification themselves to receive future weekly digests.

## Before enabling a production sender

- Configure a sender on a verified Warpbound subdomain and add the provider's DNS
  records. Use a narrowly scoped API key as a **game Worker secret**.
- Keep both sending modes disabled until the sender, TR/EN templates, test
  recipient, unsubscribe and process limits are reviewed. Enabling mail is a
  separate operational step, not a side effect of deploying the feature.
- Test on a disposable D1 database and a dedicated test inbox first. Check that
  opaque verification links are not consumed by a mail preview, that duplicate
  requests do not duplicate sends, and that opting out stops a queued digest.
- In the admin panel, “sent” means accepted by the mail provider, not proof of
  inbox delivery. Confirm delivery separately if webhooks are enabled later.
- Keep recipient data inside admin-authenticated pages. Do not export lists,
  display mail keys or verification links, or paste live addresses into tests.

## Game Worker configuration

| Name | Purpose |
| --- | --- |
| `RESEND_API_KEY` | Sending-only secret for the verified sender domain. |
| `PILOT_EMAIL_FROM` | Verified sending identity, e.g. `Warpbound <pilot@mail.warpbound.online>`. |
| `PILOT_EMAIL_TEST_TO` | One dedicated test address. Set on the game Worker; the admin UI cannot replace it. |
| `PILOT_EMAIL_TEST_ENABLED` | Set to `true` only to enable fixed-address test mail. User mail can stay disabled. |
| `PILOT_EMAIL_ENABLED` | Set to `true` to enable new-account and verification mail. |
| `PILOT_NEWSLETTER_ENABLED` | Separately set to `true` to enable the Monday 06:00 UTC digest (09:00 in Turkey). |
| `PILOT_EMAIL_ORIGIN` | Optional HTTPS origin used in live mail links. Defaults to Warpbound’s public site. |

For the test phase, leave account and newsletter mail off. The authorized
administrator can open **Pilot E-postaları**, select a template and language,
review its preview and confirm the test. Test messages use non-operational
example links and are tagged separately in the delivery log. The game Worker
reports configuration status and processes the queue on its existing cron.

## Per-pilot admin actions

- **Verification:** Sends a new link to the pilot's current account email; does not mark the address verified on send or on a GET request.
- **Password reset:** Emails a short-lived link only to a verified address; the admin never enters or sees a new password. The pilot completes a separate confirmation form.
- **Newsletter resend:** Requires both a verified address and an active subscription. Preview/confirmation does not change consent, and the sender checks it again before delivery.
- **KiPSOFT account test:** Uses the actual account address and public game URLs, not a form-supplied recipient or host. The preview never shows live token values. Test messages are separate from the weekly subscription and do not opt the account in.
