# Custom bootable NixOS Installer ISO with dotfiles pre-bundled.
#
# Build:
#   cd ~/dotfiles/nix
#   nix build .#iso --impure
#
# Flash to USB:
#   sudo dd if=result/iso/*.iso of=/dev/sdX bs=4M status=progress oflag=sync
#
# Boot on your notebook and run:
#   sudo install-notebook
{
  lib,
  pkgs,
  modulesPath,
  dotfilesRoot,
  username ? "rgnh55",
  ...
}:

let
  # Bundle the dotfiles repo directly into the ISO, filtering out Rust `target/`
  # build artifacts (~6.4 GB), `.git/`, Python caches, and Windows-only files.
  bundledDotfiles = lib.cleanSourceWith {
    name = "dotfiles-bundled";
    src = dotfilesRoot;
    filter =
      path: _type:
      let
        rel = lib.removePrefix (toString dotfilesRoot + "/") (toString path);
        base = baseNameOf (toString path);
      in
      !(
        base == "target"
        || base == ".git"
        || base == "__pycache__"
        || base == "result"
        || rel == "windows"
        || lib.hasPrefix "windows/" rel
        || rel == "repos"
        || lib.hasPrefix "repos/" rel
      );
  };

  installScript = pkgs.writeShellApplication {
    name = "install-notebook";
    runtimeInputs = with pkgs; [
      coreutils
      dosfstools
      e2fsprogs
      git
      gnugrep
      parted
      util-linux
    ];
    text = ''
      set -euo pipefail

      HOST="notebook"
      TARGET_USER="${username}"
      MOUNTED_ONLY=0
      DISK=""

      usage() {
        cat <<'EOF'
      Usage:
        sudo install-notebook [/dev/nvme0n1] [--host notebook|archlinux]
        sudo install-notebook --mounted [--host notebook|archlinux]

      Modes:
        Default    Wipes the chosen disk, creates GPT (512MiB BOOT + ext4 NIXOS),
                   copies bundled dotfiles into ~/dotfiles, and installs NixOS.
        --mounted  Skips partitioning/formatting and installs onto existing
                   /mnt and /mnt/boot mounts (useful for dual-booting).
      EOF
      }

      while [ $# -gt 0 ]; do
        case "$1" in
          --mounted) MOUNTED_ONLY=1 ;;
          --host)
            shift
            HOST="''${1:-notebook}"
            ;;
          -h|--help)
            usage
            exit 0
            ;;
          /dev/*)
            DISK="$1"
            ;;
          *)
            echo "Unknown argument: $1" >&2
            usage >&2
            exit 1
            ;;
        esac
        shift
      done

      if [ "$(id -u)" -ne 0 ]; then
        echo "Please run as root: sudo install-notebook $*" >&2
        exit 1
      fi

      if [ "$MOUNTED_ONLY" -eq 0 ]; then
        echo "=== Available disks ==="
        lsblk -d -o NAME,SIZE,MODEL,TRAN | grep -v '^loop'
        echo

        if [ -z "$DISK" ]; then
          read -r -p "Target disk to WIPE and install NixOS on (e.g. /dev/nvme0n1 or /dev/sda): " DISK
        fi

        if [ ! -b "$DISK" ]; then
          echo "Error: '$DISK' is not a valid block device." >&2
          exit 1
        fi

        echo
        echo "WARNING: ALL DATA ON $DISK WILL BE PERMANENTLY ERASED!"
        lsblk "$DISK"
        echo
        read -r -p "Type YES to confirm wiping $DISK and installing host '$HOST': " CONFIRM
        if [ "$CONFIRM" != "YES" ]; then
          echo "Aborted."
          exit 1
        fi

        # Unmount anything currently mounted under /mnt
        umount -R /mnt 2>/dev/null || true

        echo ">>> Partitioning $DISK (GPT: 512MiB EFI BOOT + ext4 NIXOS)..."
        parted -s "$DISK" \
          mklabel gpt \
          mkpart ESP fat32 1MiB 513MiB \
          set 1 esp on \
          mkpart primary ext4 513MiB 100%

        # Partition naming: nvme0n1p1 / mmcblk0p1 vs sda1
        if [[ "$DISK" == *nvme* || "$DISK" == *mmcblk* || "$DISK" == *loop* ]]; then
          BOOT_PART="''${DISK}p1"
          ROOT_PART="''${DISK}p2"
        else
          BOOT_PART="''${DISK}1"
          ROOT_PART="''${DISK}2"
        fi

        udevadm settle

        echo ">>> Formatting $BOOT_PART (FAT32 BOOT) and $ROOT_PART (ext4 NIXOS)..."
        mkfs.fat -F 32 -n BOOT "$BOOT_PART"
        mkfs.ext4 -F -L NIXOS "$ROOT_PART"

        echo ">>> Mounting filesystems at /mnt and /mnt/boot..."
        mount "$ROOT_PART" /mnt
        mkdir -p /mnt/boot
        mount -o umask=0077 "$BOOT_PART" /mnt/boot
      else
        if ! mountpoint -q /mnt || ! mountpoint -q /mnt/boot; then
          echo "Error: --mounted requires both /mnt and /mnt/boot to be mounted." >&2
          exit 1
        fi
      fi

      echo ">>> Detecting notebook hardware..."
      nixos-generate-config --root /mnt

      # Expose the target hardware-configuration.nix to `modules/nixos/hardware-generic.nix`
      # during `nixos-install` so even the very first boot uses exact hardware & UUIDs.
      mkdir -p /etc/nixos
      cp /mnt/etc/nixos/hardware-configuration.nix /etc/nixos/hardware-configuration.nix

      echo ">>> Copying bundled dotfiles into /mnt/home/$TARGET_USER/dotfiles..."
      TARGET_DOTS="/mnt/home/$TARGET_USER/dotfiles"
      mkdir -p "/mnt/home/$TARGET_USER"
      rm -rf "$TARGET_DOTS"
      cp -a --no-preserve=ownership /etc/dotfiles "$TARGET_DOTS"
      chmod -R u+w "$TARGET_DOTS"

      echo ">>> Installing NixOS flake ($TARGET_DOTS/nix#$HOST)..."
      nixos-install \
        --root /mnt \
        --no-root-passwd \
        --flake "path:$TARGET_DOTS/nix#$HOST" \
        --impure

      echo ">>> Fixing ownership of /home/$TARGET_USER/dotfiles..."
      nixos-enter --root /mnt -c "chown -R $TARGET_USER:users /home/$TARGET_USER/dotfiles"

      echo ">>> Set login password for user '$TARGET_USER':"
      nixos-enter --root /mnt -c "passwd $TARGET_USER"

      echo
      echo "============================================================"
      echo " NixOS ($HOST) installed successfully!"
      echo " Dotfiles are ready at: /home/$TARGET_USER/dotfiles"
      echo " Remove the USB drive and run: reboot"
      echo "============================================================"
    '';
  };
in
{
  imports = [
    "${modulesPath}/installer/cd-dvd/installation-cd-minimal.nix"
  ];

  # Modern kernel & full Wi-Fi/BT/GPU firmware for notebook hardware in the live ISO.
  # Disable ZFS on the ISO because OpenZFS lags behind `linuxPackages_latest`.
  boot.kernelPackages = lib.mkForce pkgs.linuxPackages_latest;
  boot.supportedFilesystems.zfs = lib.mkForce false;
  hardware.enableRedistributableFirmware = true;

  # Use NetworkManager (`nmtui` / `nmcli`) instead of minimal ISO's wpa_supplicant
  networking.networkmanager.enable = true;
  networking.wireless.enable = lib.mkForce false;

  nix.settings = {
    experimental-features = [
      "nix-command"
      "flakes"
    ];
  };

  # Bake cleaned dotfiles right into `/etc/dotfiles` inside the ISO
  environment.etc."dotfiles".source = bundledDotfiles;

  environment.systemPackages = with pkgs; [
    installScript
    git
    neovim
    parted
    e2fsprogs
    dosfstools
    gptfdisk
    nvme-cli
    btop
  ];

  # Helpful quickstart banner printed on boot
  services.getty.helpLine = ''

    ============================================================
     Custom NixOS Notebook Installer (dotfiles pre-bundled!)
    ============================================================
      1. Connect Wi-Fi (if not on Ethernet):   nmtui
      2. Wipe a disk & install automatically:  sudo install-notebook
         (or for dual-boot after mounting /mnt & /mnt/boot:
          sudo install-notebook --mounted)
    ============================================================
  '';

  image.fileName = lib.mkForce "nixos-notebook-installer.iso";

  isoImage = {
    volumeID = "NIXOS_NOTEBOOK";
    squashfsCompression = "zstd -Xcompression-level 6";
  };

  # Optional: uncomment below to make the ISO 100% offline by pre-packing the
  # full notebook system closure inside the ISO (warning: produces a much larger ISO).
  # isoImage.storeContents = [
  #   self.nixosConfigurations.notebook.config.system.build.toplevel
  # ];
}
