# SPDX-License-Identifier: GPL-3.0-or-later
%global clamav_version 1.5.5
%global jsonc_version 0.18
%global clamav_prefix %{_libexecdir}/aureaos/clamav/%{clamav_version}
%global jsonc_build_prefix %{_builddir}/json-c-static

# ClamAV's private SONAMEs must not be advertised as system-wide providers.
# Their intra-package runtime dependencies are resolved by the bundled RPATH.
%global __provides_exclude_from ^%{clamav_prefix}/lib64/.*$
%global __requires_exclude ^lib(clamav\\.so\\.12|clammspack\\.so\\.0|freshclam\\.so\\.4)(\\(|$)

Name:           aurea-shield-clamav
Version:        %{clamav_version}
Release:        4%{?dist}
Summary:        Isolated ClamAV engine for Aurea Shield
License:        GPL-2.0-or-later AND MIT
URL:            https://www.clamav.net/
Source0:        https://www.clamav.net/downloads/production/clamav-%{version}.tar.gz
Source1:        https://s3.amazonaws.com/json-c_releases/releases/json-c-%{jsonc_version}.tar.gz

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
BuildRequires:  libcurl-devel
BuildRequires:  ncurses-devel
BuildRequires:  pkgconf-pkg-config

%description
ClamAV 1.5.5 built as a private, versioned runtime for Aurea Shield.
All executables and shared libraries are installed below a dedicated
libexec directory and do not replace Fedora's ClamAV packages or command
names. JSON-C is built as a private static build dependency and linked
into libclamav to avoid exporting conflicting JSON symbols to consumers.
This package provides the engine and upstream command-line utilities only.
It does not enable a scanner daemon or an automatic database updater.

%prep
%autosetup -n clamav-%{version}
tar -xzf %{SOURCE1} -C %{_builddir}

%build
cmake -S %{_builddir}/json-c-%{jsonc_version} -B %{_builddir}/json-c-build \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX=%{jsonc_build_prefix} \
    -DCMAKE_INSTALL_LIBDIR=lib64 \
    -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
    -DBUILD_SHARED_LIBS=OFF \
    -DBUILD_STATIC_LIBS=ON \
    -DBUILD_TESTING=OFF \
    -DBUILD_APPS=OFF
cmake --build %{_builddir}/json-c-build --parallel %{?_smp_build_ncpus}
cmake --install %{_builddir}/json-c-build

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
    -DJSONC_USE_STATIC=ON \
    -DJSONC_INCLUDE_DIR=%{jsonc_build_prefix}/include/json-c \
    -DJSONC_LIBRARY=%{jsonc_build_prefix}/lib64/libjson-c.a \
    -DENABLE_EXAMPLES=OFF \
    -DENABLE_MILTER=OFF \
    -DENABLE_UNRAR=OFF \
    -DENABLE_TESTS=OFF \
    -DENABLE_JSON_SHARED=OFF

%cmake_build

%install
%cmake_install

# This package is the isolated runtime, not a development or documentation
# package. Do not ship upstream service units: Aurea Shield will own its
# service identity, sandboxing, updater and activation policy separately.
rm -rf %{buildroot}%{clamav_prefix}/include
rm -rf %{buildroot}%{clamav_prefix}/share
rm -f %{buildroot}%{clamav_prefix}/bin/clamav-config
rm -f %{buildroot}%{clamav_prefix}/lib64/pkgconfig/libclamav.pc
rm -rf %{buildroot}%{clamav_prefix}/lib64/pkgconfig
rm -f %{buildroot}%{clamav_prefix}/lib64/libclamav.so
rm -f %{buildroot}%{clamav_prefix}/lib64/libclammspack.so
rm -f %{buildroot}%{clamav_prefix}/lib64/libfreshclam.so
rm -f %{buildroot}%{_unitdir}/clamav-clamonacc.service
rm -f %{buildroot}%{_unitdir}/clamav-daemon.service
rm -f %{buildroot}%{_unitdir}/clamav-daemon.socket
rm -f %{buildroot}%{_unitdir}/clamav-freshclam-once.service
rm -f %{buildroot}%{_unitdir}/clamav-freshclam-once.timer
rm -f %{buildroot}%{_unitdir}/clamav-freshclam.service
rmdir --ignore-fail-on-non-empty %{buildroot}%{_unitdir} 2>/dev/null || :

# Static archives are build/development artifacts; only the shared runtime
# libraries belong in this package.
rm -f %{buildroot}%{clamav_prefix}/lib64/*.a

install -Dpm 0644 %{_builddir}/json-c-%{jsonc_version}/COPYING \
    %{buildroot}%{_licensedir}/%{name}/json-c-COPYING

%files
%license COPYING
%license %{_licensedir}/%{name}/json-c-COPYING
%{clamav_prefix}/bin/
%{clamav_prefix}/sbin/
%{clamav_prefix}/lib64/
%config(noreplace) /etc/aurea-shield/clamav/
%{_datadir}/aurea-shield/clamav/certs/

%changelog
* Fri Dec 11 2026 AureaOS Project <security@aureaos.invalid> - 1.5.5-4
- Remove development helpers and suppress private ClamAV SONAME capabilities.
* Fri Dec 11 2026 AureaOS Project <security@aureaos.invalid> - 1.5.5-3
- Restrict payload to runtime binaries, shared libraries, config and CVD trust.
* Fri Dec 11 2026 AureaOS Project <security@aureaos.invalid> - 1.5.5-2
- Build private static PIC json-c to avoid JSON symbol collisions.
* Fri Dec 11 2026 AureaOS Project <security@aureaos.invalid> - 1.5.5-1
- Initial isolated ClamAV runtime package for Aurea Shield.
