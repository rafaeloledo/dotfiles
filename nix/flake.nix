{
  description = "Declarative NixOS + Home Manager replication of the Arch Linux + Hyprland workstation (desktop & generic notebook)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

    home-manager = {
      url = "github:nix-community/home-manager";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    yorha = {
      url = "github:rafaeloledo/yorha";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    # Optional: uncomment if you want bleeding-edge Hyprland from upstream git
    # hyprland.url = "github:hyprwm/Hyprland";
  };

  outputs =
    {
      self,
      nixpkgs,
      home-manager,
      yorha,
      ...
    }@inputs:
    let
      system = "x86_64-linux";
      defaultUser = "rgnh55";

      # Locate the parent dotfiles repository across desktop, live ISO, and nixos-install.
      # Override with DOTFILES_DIR=/custom/path if cloned elsewhere.
      dotfilesRoot =
        let
          envDir = builtins.getEnv "DOTFILES_DIR";
          candidates =
            (nixpkgs.lib.optional (envDir != "") (/. + envDir))
            ++ [
              (/. + "/home/${defaultUser}/dotfiles")
              (/. + "/mnt/home/${defaultUser}/dotfiles")
              /etc/dotfiles
            ];
          found = builtins.filter builtins.pathExists candidates;
        in
        if found != [ ] then
          builtins.head found
        else
          throw "Could not locate dotfiles directory. Set DOTFILES_DIR or clone to /home/${defaultUser}/dotfiles (requires --impure).";

      localOverlay = import ./pkgs { inherit dotfilesRoot; };

      overlays = [
        yorha.overlays.default
        localOverlay
      ];

      pkgs = import nixpkgs {
        inherit system overlays;
        config = {
          allowUnfree = true;
          android_sdk.accept_license = true;
        };
      };

      mkHost =
        {
          hostname,
          username ? defaultUser,
          hostPath ? ./hosts/${hostname},
          extraModules ? [ ],
        }:
        let
          specialArgs = {
            inherit
              inputs
              self
              username
              hostname
              dotfilesRoot
              ;
          };
        in
        nixpkgs.lib.nixosSystem {
          inherit system specialArgs;
          modules = [
            {
              nixpkgs = {
                inherit overlays;
                config = {
                  allowUnfree = true;
                  android_sdk.accept_license = true;
                };
              };
            }
            hostPath
            home-manager.nixosModules.home-manager
            {
              home-manager = {
                useGlobalPkgs = true;
                useUserPackages = true;
                backupFileExtension = "hm-bak";
                extraSpecialArgs = specialArgs;
                users.${username} = import ./home;
              };
            }
          ]
          ++ extraModules;
        };

      mkHome =
        {
          hostname,
          username ? defaultUser,
        }:
        home-manager.lib.homeManagerConfiguration {
          inherit pkgs;
          extraSpecialArgs = {
            inherit
              inputs
              self
              username
              hostname
              dotfilesRoot
              ;
          };
          modules = [
            ./home
          ];
        };
    in
    {
      overlays.default = localOverlay;

      # Custom Rust desktop tools + bootable installer ISO
      packages.${system} = {
        inherit (pkgs)
          yorha
          ddc-slider
          katana
          whisper-hud
          yorhabar
          xmrig-blade-ui
          ;
        iso = self.nixosConfigurations.installer.config.system.build.isoImage;
      };

      # Full NixOS system configurations (each includes integrated Home Manager)
      nixosConfigurations = {
        # Portable generic notebook (auto-resolves hardware & disks on target machine)
        notebook = mkHost { hostname = "notebook"; };

        # Primary desktop workstation (ASUS TUF B550M-PLUS / Ryzen 5 5600G)
        archlinux = mkHost { hostname = "archlinux"; };

        # Custom bootable NixOS Installer ISO with dotfiles & `install-notebook` pre-bundled
        installer = nixpkgs.lib.nixosSystem {
          inherit system;
          specialArgs = {
            inherit inputs self dotfilesRoot;
            username = defaultUser;
          };
          modules = [
            ./iso
          ];
        };
      };

      # Standalone Home Manager configurations (usable on NixOS or Arch Linux)
      homeConfigurations = {
        "${defaultUser}@notebook" = mkHome { hostname = "notebook"; };
        "${defaultUser}@archlinux" = mkHome { hostname = "archlinux"; };
      };

      # Formatter for `nix fmt`
      formatter.${system} = pkgs.nixfmt;
    };
}
