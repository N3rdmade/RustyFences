# Security notice

**Update, December 2026:** Version 0.41.1 resumes updates. Installers are now built by GitHub Actions from this repository's source, and the in-app updater asks before installing anything. The ChainLink desktop verb and cross-process messaging stay removed. Installers are not code signed yet, and no Microsoft analysis of the earlier detection has been received. The notice below is kept as history.

# Distribution paused (history)

On December 16, 2026, a tester reported that Microsoft Defender quarantined the installed RustyFences executable under the detection Trojan:Win32/Bearfoos.A!ml (2147731250). The report followed a desktop ChainLink action. The cause and exact version of the installed file have not been established.

Please pause testing and sharing. Do not run cached installers or builds from repository history. Leave quarantined files in quarantine. Do not disable protection or add exclusions. Update security intelligence, run a Microsoft Defender Offline scan and check Protection History. Save work first because the offline scan restarts Windows.

For a similar detection, preserve the time, detection name, app version if known and any recorded file hash. Redact personal paths and account identifiers. Do not post executable samples, desktop contents or private layouts in public issues.

## Scope

Installers have been withdrawn from the main branch and the update manifest is paused. Older clients may show an update error. Previously downloaded or staged files and historical commits are unaffected. The old updater could run a pending installer on normal app exit.

The archived 0.41.0 build has these SHA-256 values for incident comparison only.

- Installed RustyFences.exe `2e88c523a1ab6236a9122d0fc2a3077fa98e219b95364a68f78ed7da7b933e3f`
- Installer `2520da4548f704a944d449fba26e7a7461485196ebc1cb7c6cfaf29606c9285e`

Matching a checksum identifies a build. It does not establish safety. No Microsoft review outcome has been received.

## Source review

The source on main now ignores desktop ChainLink requests, removes the updater's download and install paths, and blocks installer packaging during review. These changes do not modify installed copies. The archived executable is unsigned. The 36 downloaded registry packages matched the checksums in Cargo.lock. This check cannot establish which inputs produced the quarantined executable or explain the detection.

Before resuming distribution, correlate the detected file with the archived build, seek Microsoft analysis, review the build environment and test on an isolated Windows system. We recommend signing the application and installer.
