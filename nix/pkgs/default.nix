# Overlay exporting local Rust desktop applications from `<dotfilesRoot>/linux/desktop` workspace.
{ dotfilesRoot }:
final: _prev:
let
  mkWorkspaceCrate =
    {
      pname,
      version,
      description,
      extraNativeBuildInputs ? [ ],
      postInstall ? "",
    }:
    final.callPackage (
      {
        lib,
        rustPlatform,
        pkg-config,
        wrapGAppsHook4,
        gtk4,
        gtk4-layer-shell,
      }:
      let
        workspaceDir = dotfilesRoot + "/linux/desktop";
        src = lib.cleanSourceWith {
          src = workspaceDir;
          filter =
            path: _type:
            let
              name = baseNameOf (toString path);
            in
            name != "target" && name != ".git";
        };
      in
      rustPlatform.buildRustPackage {
        inherit pname version src postInstall;

        cargoLock = {
          lockFile = workspaceDir + "/Cargo.lock";
        };

        cargoBuildFlags = [ "-p" pname ];
        cargoTestFlags = [ "-p" pname ];

        nativeBuildInputs = [
          pkg-config
          wrapGAppsHook4
        ] ++ extraNativeBuildInputs;

        buildInputs = [
          gtk4
          gtk4-layer-shell
        ];

        meta = {
          inherit description;
          mainProgram = pname;
          platforms = lib.platforms.linux;
        };
      }
    ) { };
in
{
  ddc-slider = mkWorkspaceCrate {
    pname = "ddc-slider";
    version = "0.2.0";
    description = "DDC/CI brightness applet with native GTK4 popup for yorhabar";
    extraNativeBuildInputs = [ final.makeWrapper ];
    postInstall = ''
      wrapProgram $out/bin/ddc-slider \
        --prefix PATH : ${final.lib.makeBinPath [ final.ddcutil ]}
    '';
  };

  katana = mkWorkspaceCrate {
    pname = "katana";
    version = "0.1.0";
    description = "Katana — fast YoRHa command runner overlay for Hyprland + Fish";
  };

  yorhabar = mkWorkspaceCrate {
    pname = "yorhabar";
    version = "0.1.0";
    description = "YoRHa Bar — ultra-lean, customizable Rust + GTK4 Wayland status bar for Hyprland";
  };

  xmrig-blade-ui = mkWorkspaceCrate {
    pname = "xmrig-blade-ui";
    version = "0.1.0";
    description = "YoRHa GTK4 live mining manager & graphical sudo askpass for xmrig-blade";
  };
}
