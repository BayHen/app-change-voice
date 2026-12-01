# VoiceMorph 0.1.2 — validation draft

Changes since `dc1cd6f`:

- Validate resumed HTTP responses against the requested offset and pinned total size.
  Keep partial transfers for retry and discard a completed payload that fails its hash.
- Probe the staged managed runtime's protocol before activation. Add a runtime
  removal action that keeps voice models and the download cache.
- Log the WASAPI default input and output before and after interactive VB-CABLE
  setup. Offer to open Windows Sound Settings when defaults change, with the
  previous device names for manual restoration.
- Keep AI runtimes and voice models separate from the primary installer so Classic
  DSP is available offline. The compatibility runtime remains optional.

The production acceptance criteria are still open. See PRODUCTION_READINESS.md.

## Previous draft, 0.1.1

Changes from release branch commit f97aaca:

- Bundle the original standard VB-CABLE Pack46 ZIP and complete extracted package.
- Pin archive/file SHA-256 values and x64 setup, driver and catalog signers.
- Add an opt-in NSIS integration with administrator access, offline driver payload,
  shared-driver detection, logs, reboot handling and no driver uninstall hook.
- Detect the standard CABLE Input/CABLE Output pair through the existing Windows
  audio provider; show driver, endpoint and restart status. Prefer CABLE Input on
  first launch when no routing endpoint is saved. Preserve existing saved routing.
  Add an explicit administrator install/repair control using the bundled package.
- Add release-branch provenance checks, synchronized lockfile version validation,
  named installer packaging and SHA256SUMS.txt. Releases remain drafts.

Known limitations: this is not a production-ready standalone AI release. The
multi-GB AI runtime and authorized voice weights remain separately managed.
Unattended Pack46 driver setup is blocked until vendor arguments and return codes
are verified. Interactive setup requires a reboot and can alter Windows default
audio devices; the user must review Sound Settings. VoiceMorph's routing itself
does not change Windows defaults. Repair currently means restart/rescan and
rerunning setup; existing shared drivers are never automatically replaced.

Clean Windows 10/11, Discord/OBS, offline fresh install, upgrades, uninstall and
restart recovery must be tested before publishing. See PRODUCTION_READINESS.md.
