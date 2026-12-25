Name:       harbour-whowhom
Summary:    Offline person-to-person debt log
Version:    1.1.0
Release:    2
Group:      Qt/Qt
License:    MIT
URL:        https://github.com/boshtannik/harbour-whowhom
Source0:    %{name}-%{version}.tar.bz2
Requires:   sailfishsilica-qt5 >= 0.10.9
Requires:   libsailfishapp
BuildRequires:  rust
BuildRequires:  cargo
BuildRequires:  pkgconfig(Qt5Core)
BuildRequires:  pkgconfig(Qt5Qml)
BuildRequires:  pkgconfig(Qt5Quick)
BuildRequires:  pkgconfig(sailfishapp)

# RPM must not strip the bundle: brp-strip corrupts the Rust binary's dynamic
# symbol table and the QML bridge stops loading.
%global debug_package %{nil}
%global __strip /bin/true

# Rust target and cross toolchain prefix for the target CPU (aarch64 or armv7hl).
%if "%{_target_cpu}" == "armv7hl"
%global whowhom_rust_target armv7-unknown-linux-gnueabihf
%global whowhom_rust_env armv7_unknown_linux_gnueabihf
%global whowhom_cross_prefix armv7hl-meego-linux-gnueabi
%else
%global whowhom_rust_target aarch64-unknown-linux-gnu
%global whowhom_rust_env aarch64_unknown_linux_gnu
%global whowhom_cross_prefix aarch64-meego-linux-gnu
%endif

%description
Offline debt log for Sailfish OS: keep a separate ledger for each person,
record who gave or received how much, and see the running balance. Logs can be
protected by two PIN codes — one per participant — so neither person can add,
edit or delete an event alone. No network, no accounts, no permissions: all
data stays in one JSON file on the device.

%prep
%setup -q -n %{name}-%{version}

%build
MODE="${MBUILD_MODE:-debug}"
echo "harbour-whowhom: MBUILD_MODE=$MODE"
export WHOWHOM_BUILD_VERSION="%{version}-%{release}"
export QMAKE=%{_libdir}/qt5/bin/qmake
export SB2_RUST_TARGET_TRIPLE=%{whowhom_rust_target}
export CC_%{whowhom_rust_env}=%{whowhom_cross_prefix}-gcc
export CXX_%{whowhom_rust_env}=%{whowhom_cross_prefix}-g++
export AR_%{whowhom_rust_env}=%{whowhom_cross_prefix}-ar
case "$MODE" in
  release)
    export RUSTFLAGS="-Clink-arg=-Wl,-z,relro,-z,now -Ccodegen-units=1 -Clink-arg=-rdynamic"
    export CARGO_INCREMENTAL=0
    export CARGO_TARGET_DIR=/home/mersdk/cargo-cache/cargo/release
    cargo build --release -j 1
    ;;
  *)
    export RUSTFLAGS="-Clink-arg=-Wl,-z,relro,-z,now -Clink-arg=-rdynamic -Copt-level=1"
    export CARGO_INCREMENTAL=1
    export CARGO_TARGET_DIR=/home/mersdk/cargo-cache/cargo/debug
    cargo build -j 1
    ;;
esac

%install
MODE="${MBUILD_MODE:-debug}"
rm -rf %{buildroot}
install -Dm 755 /home/mersdk/cargo-cache/cargo/$MODE/%{whowhom_rust_target}/$MODE/harbour-whowhom -t %{buildroot}%{_bindir}
for size in 86x86 108x108 128x128 172x172; do
  install -Dm 644 icons/$size/harbour-whowhom.png \
    %{buildroot}%{_datadir}/icons/hicolor/$size/apps/harbour-whowhom.png
done
install -Dm 644 harbour-whowhom.desktop -t %{buildroot}%{_datadir}/applications
install -d %{buildroot}%{_datadir}/%{name}
cp -r qml %{buildroot}%{_datadir}/%{name}/qml
install -d %{buildroot}%{_datadir}/%{name}/translations
install -m 644 translations/*.qm %{buildroot}%{_datadir}/%{name}/translations/

desktop-file-install --delete-original    \
  --dir %{buildroot}%{_datadir}/applications    \
   %{buildroot}%{_datadir}/applications/*.desktop

%check
MODE="${MBUILD_MODE:-debug}"
if nm -D /home/mersdk/cargo-cache/cargo/$MODE/%{whowhom_rust_target}/$MODE/harbour-whowhom | grep " T main$" > /dev/null ; then
  echo "main symbol exists"
else
  echo "main symbol is missing"
  exit 1
fi

%files
%defattr(-,root,root,-)
%{_bindir}/harbour-whowhom
%{_datadir}/%{name}/qml
%{_datadir}/%{name}/translations
%{_datadir}/applications/%{name}.desktop
%{_datadir}/icons/hicolor/86x86/apps/%{name}.png
%{_datadir}/icons/hicolor/108x108/apps/%{name}.png
%{_datadir}/icons/hicolor/128x128/apps/%{name}.png
%{_datadir}/icons/hicolor/172x172/apps/%{name}.png

%postun
if [ "$1" = "0" ]; then
  for home in /home/*; do
    [ -d "$home" ] || continue
    rm -rf -- "$home/.local/share/harbour-whowhom"
    rm -rf -- "$home/.cache/harbour-whowhom"
  done
fi
