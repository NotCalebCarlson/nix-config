{ lib, pkgs, ... }:
{
  virtualisation = {
    docker.enable = true;
    libvirtd = {
      enable = true;
      qemu = {
        package = pkgs.qemu_kvm;
        runAsRoot = true;
        swtpm.enable = true;
      };
    };
    spiceUSBRedirection.enable = true;
  };

  # virtchd pulls in cloud-hypervisor (marked insecure in nixos-26.05); not needed for QEMU/KVM
  systemd.services.virtchd.path = lib.mkForce [ ];

  programs.virt-manager.enable = true;
}
