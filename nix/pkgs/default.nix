# Overlay exporting local Rust desktop applications from `<dotfilesRoot>/linux/desktop/*`
{ dotfilesRoot }:
final: _prev: {
  ddc-slider = final.callPackage ./ddc-slider.nix { inherit dotfilesRoot; };
  katana = final.callPackage ./katana.nix { inherit dotfilesRoot; };
  yorhabar = final.callPackage ./yorhabar.nix { inherit dotfilesRoot; };
  xmrig-blade-ui = final.callPackage ./xmrig-blade-ui.nix { inherit dotfilesRoot; };
}
