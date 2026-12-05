{
  lib,
  rustPlatform,
  pkg-config,
  wrapGAppsHook4,
  gtk4,
  gtk4-layer-shell,
  dotfilesRoot,
}:

let
  crateDir = dotfilesRoot + "/linux/desktop/katana";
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
  pname = "katana";
  version = "0.1.0";

  inherit src;

  cargoLock = {
    lockFile = crateDir + "/Cargo.lock";
  };

  nativeBuildInputs = [
    pkg-config
    wrapGAppsHook4
  ];

  buildInputs = [
    gtk4
    gtk4-layer-shell
  ];

  meta = {
    description = "Katana — fast YoRHa command runner overlay for Hyprland + Fish";
    mainProgram = "katana";
    platforms = lib.platforms.linux;
  };
}
