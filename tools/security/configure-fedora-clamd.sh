#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Safely validate or provision Fedora's ClamD scan profile for Aurea Shield."""

from __future__ import annotations

import argparse
import grp
import os
import pwd
import shutil
import stat
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

CONFIG = Path("/etc/clamd.d/scan.conf")
DATABASE = Path("/var/lib/clamav")
SOCKET = "/run/clamd.scan/clamd.sock"
REQUIRED = {
    "User": "clamscan",
    "DatabaseDirectory": str(DATABASE),
    "LocalSocket": SOCKET,
    "LocalSocketGroup": "virusgroup",
    "LocalSocketMode": "660",
    "StreamMaxLength": "100M",
}
FORBIDDEN = {"TCPSocket"}


class ConfigError(Exception):
    pass


def active_directives(text: str) -> dict[str, list[tuple[int, str]]]:
    found: dict[str, list[tuple[int, str]]] = {}
    for number, raw in enumerate(text.splitlines(), 1):
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            continue
        parts = stripped.split(None, 1)
        key = parts[0]
        value = parts[1].strip() if len(parts) == 2 else ""
        found.setdefault(key, []).append((number, value))
    return found


def validate_environment() -> None:
    if not Path("/usr/sbin/clamd").is_file():
        raise ConfigError("Fedora ClamD non risulta installato (/usr/sbin/clamd assente).")
    try:
        pwd.getpwnam("clamscan")
        grp.getgrnam("virusgroup")
    except KeyError as exc:
        raise ConfigError(f"Identità Fedora mancante: {exc}.") from exc
    if not DATABASE.is_dir():
        raise ConfigError(f"Database ClamAV assente: {DATABASE}.")


def inspect_config() -> tuple[str, dict[str, list[tuple[int, str]]], list[str]]:
    if CONFIG.is_symlink() or not CONFIG.is_file():
        raise ConfigError(f"{CONFIG} deve essere un file regolare e non un link simbolico.")
    try:
        text = CONFIG.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        raise ConfigError(f"Impossibile leggere {CONFIG}: {exc}") from exc

    directives = active_directives(text)
    errors: list[str] = []
    missing: list[str] = []

    for key in FORBIDDEN:
        for line, value in directives.get(key, []):
            errors.append(f"Direttiva TCP non consentita: {key} alla riga {line} ({value!r}).")

    for key, expected in REQUIRED.items():
        entries = directives.get(key, [])
        if not entries:
            missing.append(key)
            continue
        distinct = {value for _, value in entries}
        if distinct != {expected}:
            details = ", ".join(f"riga {line}: {value!r}" for line, value in entries)
            errors.append(f"Conflitto per {key}; richiesto {expected!r}, trovato {details}.")
        elif len(entries) > 1:
            errors.append(f"Direttiva {key} duplicata alle righe "
                          + ", ".join(str(line) for line, _ in entries)
                          + "; risolvere manualmente senza sovrascrivere il profilo.")

    return text, directives, missing + errors


def apply_missing(text: str, missing: list[str]) -> None:
    if os.geteuid() != 0:
        raise ConfigError("--apply richiede privilegi root; usare sudo.")
    info = CONFIG.stat(follow_symlinks=False)
    if not stat.S_ISREG(info.st_mode):
        raise ConfigError("Il profilo non è un file regolare.")

    additions = [
        "",
        "# Aurea Shield — required local scanner profile (provisioned additively)",
    ]
    additions.extend(f"{key} {REQUIRED[key]}" for key in missing)
    new_text = text.rstrip("\n") + "\n" + "\n".join(additions) + "\n"

    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    backup = CONFIG.with_name(f"{CONFIG.name}.aurea-shield-{stamp}-{os.getpid()}.bak")
    try:
        current_text = CONFIG.read_text(encoding="utf-8")
        if current_text != text:
            raise ConfigError("Il profilo è cambiato durante la verifica; nessuna modifica applicata. Ripetere --check.")
        with backup.open("xb") as backup_stream:
            with CONFIG.open("rb") as source_stream:
                shutil.copyfileobj(source_stream, backup_stream)
            backup_stream.flush()
            os.fsync(backup_stream.fileno())
        shutil.copystat(CONFIG, backup, follow_symlinks=False)
        os.chown(backup, info.st_uid, info.st_gid, follow_symlinks=False)

        fd, temp_name = tempfile.mkstemp(prefix=".scan.conf.aurea-shield.", dir=CONFIG.parent)
        try:
            with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as stream:
                stream.write(new_text)
                stream.flush()
                os.fsync(stream.fileno())
            os.chmod(temp_name, stat.S_IMODE(info.st_mode))
            os.chown(temp_name, info.st_uid, info.st_gid)
            os.replace(temp_name, CONFIG)
            dir_fd = os.open(CONFIG.parent, os.O_RDONLY | getattr(os, "O_DIRECTORY", 0))
            try:
                os.fsync(dir_fd)
            finally:
                os.close(dir_fd)
        finally:
            if os.path.exists(temp_name):
                os.unlink(temp_name)
    except OSError as exc:
        raise ConfigError(f"Provisioning non riuscito: {exc}. Backup, se creato: {backup}") from exc

    print(f"Configurazione aggiornata; backup: {backup}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true", help="sola verifica, nessuna modifica")
    mode.add_argument("--apply", action="store_true", help="aggiunge soltanto le direttive mancanti")
    args = parser.parse_args()

    try:
        validate_environment()
        text, _, result = inspect_config()
        missing = [item for item in result if item in REQUIRED]
        errors = [item for item in result if item not in REQUIRED]
        if errors:
            raise ConfigError("\n".join(errors))
        if not missing:
            print("OK: tutte le direttive ClamD richieste sono presenti e coerenti.")
            return 0
        if args.check:
            print("Direttive mancanti (nessuna modifica eseguita): " + ", ".join(missing))
            print("Dopo aver esaminato il profilo, applicare con --apply.")
            return 2
        apply_missing(text, missing)
        _, _, final_result = inspect_config()
        if final_result:
            raise ConfigError("Verifica successiva fallita: " + "; ".join(final_result))
        print("OK: profilo aggiornato e verificato. ClamD non è stato avviato né abilitato.")
        return 0
    except (ConfigError, OSError) as exc:
        print(f"ERRORE: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
