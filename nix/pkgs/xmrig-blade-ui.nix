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
  crateDir = dotfilesRoot + "/linux/desktop/xmrig-blade-ui";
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
  pname = "xmrig-blade-ui";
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
    description = "YoRHa GTK4 layer-shell overlay and graphical sudo askpass for xmrig-blade";
    mainProgram = "xmrig-blade-ui";
    platforms = lib.platforms.linux;
  };
}
