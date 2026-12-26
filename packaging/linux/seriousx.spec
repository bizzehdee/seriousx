# Built by COPR from the source package that .copr/Makefile makes, without a
# network (#219). The Makefile puts the version of the tag in.
Name:           seriousx
Version:        0.0.0
Release:        1%{?dist}
Summary:        A native Xbox Remote Play client
License:        GPL-3.0-or-later
URL:            https://github.com/bizzehdee/seriousx
Source0:        %{name}-%{version}.tar.xz
ExclusiveArch:  x86_64

BuildRequires:  alsa-lib-devel
BuildRequires:  cargo >= 1.97
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  pkgconf-pkg-config
BuildRequires:  rust >= 1.97
Recommends:     mesa-vulkan-drivers

# The release build has no debug information to split off.
%global debug_package %{nil}
# Fedora compiles C for link-time optimisation by GCC, which Rust's linking
# of the C code in the crates does not do.
%global _lto_cflags %{nil}
%global app com.bizzeh.seriousx

%description
It streams games from the user's own Xbox console, with video, sound,
controller, keyboard and mouse.

%prep
%autosetup

%build
export CARGO_HOME="$PWD/cargo-home" CARGO_NET_OFFLINE=true
# COPR brings new versions, so the client does not offer to look for them.
export SERIOUSX_UPDATED_BY_REPOSITORY=1
cargo build --release --locked -p seriousx-app

%install
install -D -m 0755 target/release/seriousx %{buildroot}%{_bindir}/seriousx
install -D -m 0644 packaging/linux/%{app}.desktop %{buildroot}%{_datadir}/applications/%{app}.desktop
install -D -m 0644 docs/design/logo.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/%{app}.svg
install -D -m 0644 packaging/linux/70-seriousx-xbox-controllers.rules %{buildroot}%{_prefix}/lib/udev/rules.d/70-seriousx-xbox-controllers.rules

%files
%license LICENSE
%doc NOTICE
%{_bindir}/seriousx
%{_datadir}/applications/%{app}.desktop
%{_datadir}/icons/hicolor/scalable/apps/%{app}.svg
%{_prefix}/lib/udev/rules.d/70-seriousx-xbox-controllers.rules
