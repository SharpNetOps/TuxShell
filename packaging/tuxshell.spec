Name: tuxshell
Version: %{appversion}
Release: 1
Summary: SSH client with saved hosts and tabbed terminals
License: MIT
URL: https://github.com/SharpNetOps/TuxShell
ExclusiveArch: x86_64
Requires: libsecret libglvnd-glx libglvnd-egl libX11 libXcursor libXi libXrandr libxcb libxkbcommon libxkbcommon-x11 libwayland-client libwayland-cursor libwayland-egl dejavu-sans-mono-fonts
Recommends: gnome-keyring
Recommends: xdg-desktop-portal
%global debug_package %{nil}
%global _build_id_links none

%description
TuxShell is a graphical SSH client with server key verification and tabbed terminals.

%install
mkdir -p "%{buildroot}"
cp -a "%{payload}" "%{buildroot}/usr"

%files
/usr/bin/tuxshell
/usr/share/applications/tuxshell.desktop
/usr/share/icons/hicolor/256x256/apps/tuxshell.png
/usr/share/doc/tuxshell
%license /usr/share/licenses/tuxshell/LICENSE
