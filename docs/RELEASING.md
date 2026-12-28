# Releasing the Windows app

## Once: the signing key

Installed apps only accept updates signed with your key. In PowerShell, from the project folder:

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup-signing.ps1
```

It creates the key in `~\.cozy-pomodoro` and saves the repository secrets `UPDATE_PUBKEY`, `SIGNING_KEY` and `SIGNING_PASSWORD`. **Keep a copy of that folder somewhere safe**: if it is lost, installed apps can never update again.

## Every version

1. Merge the changes into `main`.
2. On GitHub: *Actions* > *Release Windows App* > *Run workflow*, with a new tag such as `v1.1.1`, higher than the last one and a line about what is new.

It runs the tests, builds, signs and publishes the release. Installed apps look for new versions a few seconds after opening and every 6 hours, and show a "New version" button. Versions 1.0.0 and 1.1.0 were published before this existed, so whoever has them must download the next one by hand.

## Rules

- Never change the signing key, `identifier` or `productName` once people have the app.
- To fix a bad version, publish a higher one. Apps never go back to a lower number.

The web app is published by itself on every push to `main`.
