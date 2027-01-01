#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Apply AureaOS package provenance policy before KIWI resolves image packages.
set -Eeuo pipefail

fail() {
    printf 'AureaOS Fedora package policy: %s\n' "$*" >&2
    exit 1
}

DNF_CONFIG=/etc/dnf/dnf.conf
install -d -m 0755 /etc/dnf
if [[ ! -e "$DNF_CONFIG" ]]; then
    printf '[main]\n' > "$DNF_CONFIG"
fi
[[ -f "$DNF_CONFIG" && ! -L "$DNF_CONFIG" ]] || fail "DNF5 configuration is not a regular file"

# The bootstrap transaction has already happened when KIWI invokes this hook.
# Refuse to continue if any bootstrap dependency brought in a Fedora font payload:
# such a package was downloaded too early for this policy to prevent it.
command -v rpm >/dev/null 2>&1 || fail "RPM query tool is unavailable in the bootstrapped root"
bootstrap_font_packages="$(rpm -qa --qf '%{NAME}\n' 'google-noto-*' '*-fonts' '*-font' '*-font-*' 2>&1)" || {
    printf '%s\n' "$bootstrap_font_packages" >&2
    fail "could not audit font packages installed during bootstrap"
}
if [[ -n "$bootstrap_font_packages" ]]; then
    printf '%s\n' "$bootstrap_font_packages" >&2
    fail "bootstrap installed Fedora font payloads before the DNF5 exclusion policy could run"
fi

# DNF5 global excludes remove matching RPMs from the available package set.
# This runs after bootstrap and before KIWI installs the image package list.
# Keep fontconfig/FreeType infrastructure available; exclude font payloads.
temporary_config="$(mktemp /etc/dnf/.dnf.conf.XXXXXX)"
trap 'rm -f -- "$temporary_config"' EXIT
awk '
    BEGIN { in_main = 0; saw_main = 0; wrote_excludes = 0 }
    /^\[main\][[:space:]]*$/ {
        if (in_main && !wrote_excludes) {
            print "excludepkgs=google-noto-*,*-fonts,*-font,*-font-*"
            wrote_excludes = 1
        }
        in_main = 1
        saw_main = 1
        print
        next
    }
    /^\[[^]]+\][[:space:]]*$/ {
        if (in_main && !wrote_excludes) {
            print "excludepkgs=google-noto-*,*-fonts,*-font,*-font-*"
            wrote_excludes = 1
        }
        in_main = 0
        print
        next
    }
    in_main && /^[[:space:]]*excludepkgs[[:space:]]*=/ {
        if (!wrote_excludes) {
            value = $0
            sub(/^[^=]*=/, "", value)
            gsub(/^[[:space:]]+|[[:space:]]+$/, "", value)
            if (value == "") {
                value = "google-noto-*,*-fonts,*-font,*-font-*"
            } else {
                value = value ",google-noto-*,*-fonts,*-font,*-font-*"
            }
            print "excludepkgs=" value
            wrote_excludes = 1
        }
        next
    }
    { print }
    END {
        if (!saw_main) {
            print "[main]"
            print "excludepkgs=google-noto-*,*-fonts,*-font,*-font-*"
        } else if (in_main && !wrote_excludes) {
            print "excludepkgs=google-noto-*,*-fonts,*-font,*-font-*"
        }
    }
' "$DNF_CONFIG" > "$temporary_config"
chmod 0644 "$temporary_config"
mv -f -- "$temporary_config" "$DNF_CONFIG"
trap - EXIT

# Confirm the package manager sees no repository-provided font payloads before
# KIWI begins the image transaction. A failed query is a policy failure too.
command -v dnf5 >/dev/null 2>&1 || fail "DNF5 is unavailable in the bootstrapped root"
visible_font_packages="$(dnf5 repoquery --available --qf '%{name}' 'google-noto-*' '*-fonts' '*-font' '*-font-*' 2>&1)" || {
    printf '%s\n' "$visible_font_packages" >&2
    fail "could not verify repository font exclusions"
}
if [[ -n "$visible_font_packages" ]]; then
    printf '%s\n' "$visible_font_packages" >&2
    fail "Fedora font payloads remain visible after applying DNF5 excludes"
fi

printf '%s\n' "AureaOS package provenance policy applied before image package resolution."
