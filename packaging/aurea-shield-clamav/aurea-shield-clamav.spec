# SPDX-License-Identifier: GPL-3.0-or-later
%global clamav_version 1.5.5
%global clamav_prefix %{_libexecdir}/aureaos/clamav/%{clamav_version}

Name:           aurea-shield-clamav
Version:        %{clamav_version}
Release:        1%{?dist}
Summary:        Isolated ClamAV engine for Aurea Shield
License:        GPL-2.0-or-later
URL:            https://www.clamav.net/
Source0:        https://www.clamav.net/downloads/production/clamav-%{version}.tar.gz

BuildRequires:  cmake
BuildRequires:  cmake-rpm-macros
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  make
BuildRequires:  rust
BuildRequires:  cargo
BuildRequires:  openssl-devel
BuildRequires:  zlib-ng-compat-devel
BuildRequires:  bzip2-devel
BuildRequires:  libxml2-devel
BuildRequires:  pcre2-devel
BuildRequires:  json-c-devel
BuildRequires:  libcurl-devel
BuildRequires:  ncurses-devel
BuildRequires:  pkgconf-pkg-config

%description
ClamAV 1.5.5 built as a private, versioned runtime for Aurea Shield.
All executables and libraries are installed below a dedicated libexec
directory and do not replace Fedora's ClamAV packages or command names.
This package provides the engine and upstream command-line utilities only.
It does not enable a scanner daemon or an automatic database updater.

%prep
%autosetup -n clamav-%{version}

%build
%cmake \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX=%{clamav_prefix} \
    -DCMAKE_INSTALL_BINDIR=bin \
    -DCMAKE_INSTALL_SBINDIR=sbin \
    -DCMAKE_INSTALL_LIBDIR=lib64 \
    -DCMAKE_INSTALL_RPATH='$ORIGIN/../lib64' \
    -DAPP_CONFIG_DIRECTORY=/etc/aurea-shield/clamav \
    -DDATABASE_DIRECTORY=/var/lib/aurea-shield/clamav \
    -DCVD_CERTS_DIRECTORY=/usr/share/aurea-shield/clamav/certs \
    -DENABLE_EXAMPLES=OFF \
    -DENABLE_MILTER=OFF \
    -DENABLE_UNRAR=OFF \
    -DENABLE_TESTS=OFF \
    -DENABLE_JSON_SHARED=OFF

%cmake_build

%install
%cmake_install

%files
%license COPYING
%{clamav_prefix}/bin/
%{clamav_prefix}/sbin/
%{clamav_prefix}/lib64/
%config(noreplace) /etc/aurea-shield/clamav/
%{_datadir}/aurea-shield/clamav/certs/

%changelog
* Fri Dec 11 2026 AureaOS Project <security@aureaos.invalid> - 1.5.5-1
- Initial isolated ClamAV runtime package for Aurea Shield.
