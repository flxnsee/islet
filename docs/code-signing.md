# Code signing policy

Islet 0.4.1 and earlier shipped without Windows signatures. The workflow
for future releases requires [SignPath Foundation approval](https://signpath.org/apply)
before the first signed build. A Tauri `.msi.sig` file lets the app check an
update. Windows checks a separate signature embedded in each file.

## Check a download

Get Setup or the MSI from [Islet releases](https://github.com/flxnsee/islet/releases).
For a signed release, right-click the download and open **Properties >
Digital Signatures**. Select **SignPath Foundation** and open **Details**.
Windows should say the signature is OK. Stop if the signature is missing,
invalid or from a different publisher. A new signed file can still trigger
[Microsoft Defender SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation).

For an older unsigned download, you can compare its SHA-256 hash with the
one GitHub shows beside the release asset. In PowerShell, run
`Get-FileHash .\Islet_0.4.1_x64_Setup.exe` from your download folder,
using the actual filename. A match confirms that you have the same bytes
as the GitHub download. It does not verify a Windows publisher.

For builds signed under the Foundation program, the signing credit is
“Free code signing provided by [SignPath.io](https://signpath.io/),
certificate by [SignPath Foundation](https://signpath.org/)”.

## Who signs a release

[@flxnsee](https://github.com/flxnsee) is the repository owner, committer,
reviewer and signing approver. The owner reviews contributions and changes
to build scripts before merging, and checks the source commit and workflow
run before approving each signing request. Signing is limited to Islet's
own binaries built on GitHub-hosted runners from reviewed release tags.

## Privacy policy

Islet reads window titles, media information, system status and, with
permission, notifications on your PC. Islet does not send this content to
a server or collect analytics. Settings and pinned apps stay on your PC.

Automatic update checks contact GitHub. You can turn off **Look for updates**
in Settings. Downloads start when you request an update. GitHub receives
normal network request data such as your IP address. The fallback version
check also sends Islet's version. See the
[GitHub privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
The installer can download WebView2 from Microsoft if it is missing.
Windows and WebView2 are covered by the
[Microsoft privacy statement](https://privacy.microsoft.com/privacystatement).

## Maintainer setup

1. Review the [Foundation terms](https://signpath.org/terms), enable MFA on
   GitHub and SignPath, and [apply for Islet](https://signpath.org/apply).
   The Foundation decides whether the project qualifies.
2. After acceptance, install the [SignPath GitHub App](https://docs.signpath.io/trusted-build-systems/github)
   for `flxnsee/islet`. Link the project to the GitHub.com trusted build
   system. Require manual approval for the release policy and restrict
   signing to release tags from this repository.
3. Create two [artifact configurations](https://docs.signpath.io/artifact-configuration/)
   with slugs [`msi`](../.github/signing/msi.xml) and
   [`setup`](../.github/signing/setup.xml). Import the linked XML into
   SignPath. Keep both copies in sync when the packaging changes.
4. In [Actions variables](https://github.com/flxnsee/islet/settings/variables/actions),
   set `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG` and
   `SIGNPATH_SIGNING_POLICY_SLUG` to the values from SignPath. In
   [Actions secrets](https://github.com/flxnsee/islet/settings/secrets/actions),
   add `SIGNPATH_API_TOKEN` for a submitter without approval rights.
   Keep the existing `TAURI_SIGNING_PRIVATE_KEY` and its optional password.

## Release checklist

1. Tag the reviewed commit on `main` with `v` and the version from
   `tauri.conf.json`. Follow the [Release workflow](https://github.com/flxnsee/islet/actions/workflows/release.yml).
2. Review the first request for `islet.exe` and its MSI. After approval,
   Windows verifies the timestamped signatures on both. Setup embeds that
   signed MSI. Review the second request for Setup. Each request has an
   hour to complete.
3. The workflow checks Setup's signature and embedded MSI, signs the MSI
   for the updater and creates a draft. Check the four assets and test an
   upgrade before publishing. Missing credentials or a failed verification
   stop the workflow. Local builds from `npm run setup` stay unsigned.
