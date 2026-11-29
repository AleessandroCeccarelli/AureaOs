# SPDX-License-Identifier: GPL-3.0-or-later
"""Fedora 45 compatibility shim for KIWI NG's DNF5 backend.

KIWI NG currently appends the legacy plugin selector
--disable-plugin=priorities,versionlock to every DNF5 command. Fedora 45's DNF5
does not ship those DNF4 plugins and exits non-zero when asked to disable
nonexistent plugin names. Versionlock is a built-in DNF5 command, not a plugin.

This process-local patch removes only that obsolete argument after KIWI builds
its DNF5 argument vector. It does not modify the installed KIWI package and
becomes a no-op if upstream removes the argument.
"""

try:
    from kiwi.repository.dnf5 import RepositoryDnf5
except ImportError:
    RepositoryDnf5 = None

if RepositoryDnf5 is not None:
    _original_post_init = RepositoryDnf5.post_init

    def _fedora45_post_init(self, custom_args=None):
        _original_post_init(self, custom_args or [])
        self.dnf_args = [
            argument
            for argument in self.dnf_args
            if argument != "--disable-plugin=priorities,versionlock"
        ]

    RepositoryDnf5.post_init = _fedora45_post_init
