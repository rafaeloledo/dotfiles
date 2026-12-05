{
  lib,
  rustPlatform,
  pkg-config,
  wrapGAppsHook4,
  gtk4,
  gtk4-layer-shell,
  ddcutil,
  makeWrapper,
  dotfilesRoot,
}:

let
  crateDir = dotfilesRoot + "/linux/desktop/ddc-slider";
  src = lib.cleanSourceWith {
    src = crateDir;
    filter =
      path: _type:
      let
        name = baseNameOf (toString path);
      in
      name != "target" && name != ".git";
  };
in
rustPlatform.buildRustPackage {
  pname = "ddc-slider";
  version = "0.2.0";

  inherit src;

  cargoLock = {
    lockFile = crateDir + "/Cargo.lock";
  };

  nativeBuildInputs = [
    pkg-config
    wrapGAppsHook4
    makeWrapper
  ];

  buildInputs = [
    gtk4
    gtk4-layer-shell
  ];

  # Matches `just ddc-slider-install` which removes the unused ddc-slider-tui binary
  postInstall = ''
    rm -f $out/bin/ddc-slider-tui
    wrapProgram $out/bin/ddc-slider \
      --prefix PATH : ${lib.makeBinPath [ ddcutil ]}
  '';

  meta = {
    description = "DDC/CI brightness applet with native GTK4 popup for yorhabar";
    mainProgram = "ddc-slider";
    platforms = lib.platforms.linux;
  };
}
