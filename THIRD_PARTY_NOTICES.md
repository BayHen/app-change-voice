# Third-party notices

## VB-CABLE Virtual Audio Device — VB-Audio Software

VB-CABLE is donationware; all participations are welcome.
Origin: https://www.vb-cable.com / https://vb-audio.com/Cable/.
Support or purchase a license: https://vb-audio.com/Services/licensing.htm.
Copyright Vincent Burel / VB-Audio Software. All rights reserved.

VoiceMorph includes the original standard VB-CABLE Pack46 ZIP and every extracted
file unchanged, including readme.txt, licenses, setup programs, signed drivers and
catalogs. No VB-CABLE file is modified, rebranded or re-signed. Additional cables
A+B and C+D are not included. The original end-user agreement in
vbcable/package/readme.txt applies to VB-CABLE.

The vendor's current "VB-CABLE Distribution with another product" terms permit
embedding the unchanged standard package and silent deployment while preserving
attribution and the donationware model. Retrieved 2026-12-01:
https://vb-audio.com/Services/licensing.htm.
The older package readme requires author agreement for integrated installation;
the current website supplies a public bundling grant. Professional deployments
where users cannot independently identify or support VB-CABLE require the
appropriate license quantities from the VB-Audio webshop. The distributor must
determine and satisfy those obligations before deployment.

Pinned source: https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip

SHA-256: `bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90`

Windows 10/11 x64 INF driver version: `3.5.2.0` (2026-10-31).
The digest was calculated from the official HTTPS download; no independent
vendor-published checksum was found. Authenticode chain verification and pinned
file hashes supplement transport integrity. See vbcable/package-lock.json.

VB-CABLE is a shared system driver. VoiceMorph does not uninstall it, replace an
existing installation, import publisher certificates, or disable Windows driver
signature enforcement. Windows must restart after installation.

## AI runtime and voice models

The existing AI runtime is separately managed and retains its upstream notices
under ai-sidecar/notices and the installed runtime notices directory. This release
candidate does not claim that the optional multi-GB inference environment or
voice weights have completed production redistribution review. Voice models
remain subject to their owners' licenses and consent requirements. Do not describe
this candidate as a standalone offline AI distribution. The primary installer
ships no AI voice weights. The evaluated compatibility recipe pins upstream
components and installs them on explicit request. A supported replacement must
carry its own reviewed dependency and asset notices.
