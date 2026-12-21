# Code signing policy

**Status: not yet signed.** James has applied, or is about to apply, for free
code signing from the [SignPath Foundation](https://signpath.org). Until a
release says otherwise, Windows packages are unsigned and the Mac app is not
notarized. Each release's `release-metadata.json` and release notes state
exactly what was signed. James remains a
[developer preview](END_USER_READINESS.md).

Once the Foundation accepts the project, Windows releases will carry:
free code signing provided by [SignPath.io](https://signpath.io), certificate
by [SignPath Foundation](https://signpath.org). Windows will then name
"SignPath Foundation" as the publisher. A signature confirms which project
published a file; it does not make the software safe, and Windows may still
warn about a newly signed app until it builds reputation. Verify every
download as [INSTALLER.md](INSTALLER.md#check-a-download) describes, and if
your device warns or blocks James, stop and leave its protections on.

## What is signed

Only files built from this repository's source by the
[James desktop workflow](../.github/workflows/desktop.yml) on GitHub-hosted
runners, for a `v*` release:

- `james.exe`, published as `James-<version>-windows-x64-portable.exe` and
  installed by the setup program;
- `James-<version>-windows-x64-setup.exe`, the per-user installer.

Nothing else is signed: no third-party program, no file built outside that
workflow, and no build from a pull request or an ordinary push. The
uninstaller that Inno Setup writes during installation is not signed.

Every signed file contains only James's own code and open-source libraries
under their own licences, listed in the `THIRD-PARTY-NOTICES.txt` shipped
with it. James is MIT-licensed.

## Team roles

| Role | People |
| --- | --- |
| Committers and reviewers | [topherchris420](https://github.com/topherchris420) |
| Approvers | [topherchris420](https://github.com/topherchris420) |

Committers and reviewers may change the source. Approvers review and approve
each signing request in SignPath; every release requires an approval. Everyone
in these roles uses multi-factor authentication on GitHub and SignPath.

## Privacy

This program will not transfer any information to other networked systems
unless specifically requested by the user or the person installing or
operating it.

James connects to model, Lab, Freefall and Shepherd servers on the same
computer through loopback addresses. Optional Google Cloud speech, off by
default, sends text the user selects for playback to Google. James has no
telemetry, automatic crash uploads or automatic update checks. See
[SECURITY.md](../SECURITY.md) and the privacy section of the
[README](../README.md#your-context-your-call).

## Reporting a problem

If you believe a signed James file was built from something other than this
repository's reviewed source, or was signed in breach of this policy, report
it as described in [SECURITY.md](../SECURITY.md#reporting).
