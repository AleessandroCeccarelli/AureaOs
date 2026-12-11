<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Diagnostics

This directory stores opt-in diagnostic reports from native hardware sessions. Reports are written under `diagnostics/runs/<YYYYMMDD-HHMMSS>/`; they are not source code and must be reviewed before sharing or committing.

## Current repository capability

The repository currently contains a previous-boot diagnostic collector, but does not contain the native hardware-test launcher previously referenced by older instructions. The collector does not start a test, create a run directory or synthesize missing session metadata. Do not treat it as a replacement for the missing launcher.

To collect diagnostics for an existing run, the run directory must already contain `run-info.txt`. From the repository root, run:

```bash
bash tools/diagnostics/collect-previous-boot.sh 20261120-083000
```

The optional second argument selects `--previous-boot` (default) or `--current-boot`.

## Collection scope

The collector attempts to collect:

- Kernel journal entries for the selected boot.
- Messages attributed to the `aurea-desktop` process.
- Aurea Desktop application log entries bounded by the recorded session timestamps.
- A time-bounded `coredumpctl` index when available; core-dump contents are never copied.

It first tries the current user's journal permissions and then uses non-interactive `sudo` if needed. Elevated access is limited to journal collection; report files remain owned by the logged-in user. MAC addresses in collected journal output are redacted and report files are set to mode 600.

The collector does not export the machine-wide system journal. It does not collect documents, browser data, user files, passwords, tokens or private keys.

## Requirements and limitations

- The run directory and `run-info.txt` must already exist.
- `journalctl`, `date`, `awk`, `chmod` and `grep` are required.
- Previous-boot journal data is available only if systemd retained it. The collector does not enable persistent journaling or change system configuration.
- A hard lock can prevent the kernel from flushing its final messages. No collector can recover events that were never written to persistent storage.
- Review every report before sharing it or committing it. Do not commit unrelated files, core dumps, build artifacts or private diagnostic material.
