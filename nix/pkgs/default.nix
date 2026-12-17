# Overlay exporting xmrig-blade-ui from `<dotfilesRoot>/linux/desktop`.
# (`katana`, `whisper-hud`, `yorhabar`, `ddc-slider`, and `yorha-ui` come from the `yorha` flake input.)
{ dotfilesRoot }:
final: _prev:
let
  workspaceDir = dotfilesRoot + "/linux/desktop";
  src = final.lib.cleanSourceWith {
    src = workspaceDir;
    filter =
      path: _type:
      let
        name = baseNameOf (toString path);
      in
      name != "target" && name != ".git";
  };
in
{
  xmrig-blade-ui = final.callPackage (
    {
      lib,
      rustPlatform,
      pkg-config,
      wrapGAppsHook4,
      gtk4,
      gtk4-layer-shell,
    }:
    rustPlatform.buildRustPackage {
      pname = "xmrig-blade-ui";
      version = "0.1.0";
      inherit src;

      cargoLock = {
        lockFile = workspaceDir + "/Cargo.lock";
      };

      cargoBuildFlags = [ "-p" "xmrig-blade-ui" ];
      cargoTestFlags = [ "-p" "xmrig-blade-ui" ];

      nativeBuildInputs = [
        pkg-config
        wrapGAppsHook4
      ];

      buildInputs = [
        gtk4
        gtk4-layer-shell
      ];

      meta = {
        description = "YoRHa GTK4 live mining manager & graphical sudo askpass for xmrig-blade";
        mainProgram = "xmrig-blade-ui";
        platforms = lib.platforms.linux;
      };
    }
  ) { };
}
