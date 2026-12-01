# Production release readiness — 2026-12-01

Status: BLOCKED. Candidate implementation for review; do not publish stable.

## Audit

Baseline: release branch f97aaca, clean checkout; origin/release matched it.
React 19 / TypeScript / Vite frontend; Tauri 2 desktop; Rust CPAL Windows WASAPI
device capture/render, bounded queues and resampling, DSP chain, independent
virtual output sink and recording taps. AI inference uses a managed Python/RVC
stdio sidecar. Existing device IDs/fingerprints restore routing selection across
restart; audio capture still starts through the existing explicit user action.
Automatic first-run selection is restricted to standard VB-CABLE, preserving
existing configured devices. No Windows default-device setter was added.

Version 0.1.1 is synchronized across npm/Tauri/Cargo and lockfiles.
Previous release workflow accepted arbitrary version tags; new checks require
the exact release branch tip and synchronized stable SemVer tag. Branch pushes
produce candidate artifacts; tagged releases stay drafts. Existing Git history
is retained. CI now includes release branch pushes.

## Driver evidence

Official Pack46 archive downloaded over HTTPS on 2026-12-01. Windows 10/11 x64
INF: 3.5.2.0, dated 2026-10-31. Archive SHA-256:
bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90.
Windows Get-AuthenticodeSignature returned Valid for setup x64, win10 x64 SYS and
CAT. File hashes and signer thumbprints are pinned in resources/vbcable/package-lock.json.
The original ZIP and all 31 extracted files are retained unchanged.

Distribution terms: https://vb-audio.com/Services/licensing.htm, section
"VB-CABLE Distribution with another product", checked 2026-12-01. Attribution,
donation access, original end-user terms and professional deployment obligations
are documented in THIRD_PARTY_NOTICES.md. No A/B/C/D cable packages are included.

## Critical gaps

- No verified vendor documentation for Pack46 silent flags or exit codes was
  located. Interactive vendor setup is integrated; explicit silent driver setup
  fails with a log. Do not substitute third-party flag claims as vendor evidence.
- AI runtime remains a separate approximately 3.90 GiB download / 13 GiB install.
  Existing local runtime candidate is not approved evidence for redistribution.
  Python 3.10.11 is end of support. Dependency/security review, current runtime
  qualification and authorized voice asset review remain required. A single NSIS
  payload also needs a size/format feasibility check before embedding that runtime.
- Vendor driver setup can change Windows defaults. No automatic restore or
  independent consent control exists for that vendor behavior yet; the installer
  explains it before consent. This falls short of the requested default-mic guarantee.
- Existing incomplete/shared drivers are retained and reported as errors. The
  in-app elevated install/repair control verifies the bundled package and starts
  vendor setup for missing drivers. Existing incomplete drivers require restart
  and vendor-guided repair; no destructive automatic replacement is attempted.
- No application Authenticode signing certificate was supplied. Tauri updater
  signing is a separate mechanism and requires the configured GitHub secrets.

## Validation

Baseline actual results: frontend 35 passed; Rust 128 passed, 21 ignored; ESLint,
TypeScript/Vite build and original version check passed. Post-change results and
artifact evidence are recorded below after execution.

Post-change checks: frontend 35 passed; Rust 130 passed, 21 explicitly ignored;
Clippy with warnings denied passed. Original archive, all 31 extracted file hashes,
and three x64 Authenticode signatures verified. Four PowerShell scripts passed
syntax parsing. The NSIS installer has not been executed on the host;
no shared system driver was modified during implementation.

Existing-driver script check was actually performed on the development host:
signed VB-CABLE 3.3.1.7 with a working endpoint pair was detected, script exit 0,
"Compatible endpoint pair already present; shared driver retained." An additional
errored VB-CABLE media instance was also visible on this non-clean host. This
checks the skip path only, not a fresh installation, installer UI or upgrade.
Logs are under ProgramData/VoiceMorph/installer-logs.

Frontend TypeScript/Vite, ESLint, Prettier, Cargo fmt, Clippy and version checks
passed. The tamper-negative test rejected an altered copy of the driver archive.

## Build evidence

Windows x64 optimized native build and NSIS packaging completed successfully.
The generated NSIS script includes all 31 original driver files, the original ZIP,
verification/install scripts and notices. It uses administrator install mode and
Microsoft's genuine offline WebView2 runtime installer (294,302,984 bytes), whose
Authenticode signature was checked and returned Valid / Microsoft Corporation.
The resulting installer is approximately 292.07 MiB. Product/file version is 0.1.1.

Local review packaging disables updater artifact generation because signing keys
were not supplied. The VoiceMorph executable/installer are not Authenticode signed;
the bundled vendor files retain their original signatures. Initial packaging
attempts encountered restricted networking, staging permissions and a hook syntax
error; these were resolved before the successful final package. The final package
reused the compiled NSIS-patched executable with --no-binary-patching.

Deliverables are generated under release-artifacts with the requested
VoiceMorph_v0.1.1_x64_Setup.exe name and SHA256SUMS.txt. Consult that checksum file
for the exact digest; no clean-machine validation is implied by a successful build.

Manual clean-machine matrix — every item NOT PERFORMED in this session:

| Scenario                                     | Windows 10 x64 | Windows 11 x64 |
| -------------------------------------------- | -------------- | -------------- |
| Fresh install without driver                 | Not performed  | Not performed  |
| Existing driver / incomplete driver          | Not performed  | Not performed  |
| Offline install / start                      | Not performed  | Not performed  |
| Physical microphone capture                  | Not performed  | Not performed  |
| Real-time AI conversion / virtual microphone | Not performed  | Not performed  |
| Discord / OBS                                | Not performed  | Not performed  |
| Failure / UAC denial / reboot recovery       | Not performed  | Not performed  |
| Upgrade / uninstall retains shared driver    | Not performed  | Not performed  |

Required acceptance: record OS builds, installer digest, driver version, endpoint
IDs, audio sample rates, app/driver logs and actual target-app recordings for each
scenario. Confirm defaults remain unchanged or restore them with user consent.
Do not promote this draft until all critical gaps are closed.
