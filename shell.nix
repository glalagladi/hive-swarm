{ pkgs ? import <nixpkgs> {} }:

pkgs.mkShell {
  packages = with pkgs; [
    bash
    cargo
    clippy
    rustfmt
    rustc
    git
    nodejs_22
    python312
    uv
    pkg-config
    glib
    gtk3
    webkitgtk_4_1
    libsoup_3
    libayatana-appindicator
    librsvg
    xdo
    openssl
    dbus
  ];
}
