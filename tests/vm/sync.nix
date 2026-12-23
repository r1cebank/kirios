{ self }:
{ lib, pkgs, ... }:
let
  fixtures = ../fixtures/profile;
  # Test-only certificate for the fixture server; its key protects nothing.
  certificate =
    pkgs.runCommand "kirios-sync-test-certificate" { nativeBuildInputs = [ pkgs.openssl ]; }
      ''
        mkdir "$out"
        openssl req -x509 -newkey rsa:2048 -nodes -days 36500 -subj /CN=server \
          -addext subjectAltName=DNS:server -keyout "$out/key.pem" -out "$out/cert.pem"
      '';
in
{
  name = "kirios-sync";
  extraPythonPackages = p: [ p.jsonschema ];
  nodes.server =
    { config, ... }:
    {
      environment.systemPackages = [
        pkgs.gitMinimal
        pkgs.openssl
      ];
      users.groups.git = { };
      users.users.git = {
        isSystemUser = true;
        group = "git";
        home = "/srv/git";
        homeMode = "755";
        createHome = true;
        shell = pkgs.bashInteractive;
      };
      services.openssh = {
        enable = true;
        settings.PasswordAuthentication = false;
      };
      services.nginx = {
        enable = true;
        virtualHosts.server = {
          onlySSL = true;
          sslCertificate = "${certificate}/cert.pem";
          sslCertificateKey = "${certificate}/key.pem";
          root = config.users.users.git.home;
          basicAuthFile = "/run/sync-test-htpasswd";
        };
      };
      networking.firewall.allowedTCPPorts = [ 443 ];
    };
  nodes.machine = {
    imports = [
      self.nixosModules.core
      self.nixosModules.capabilities
      self.nixosModules.uefi
      self.nixosModules.profile
      self.inputs.home-manager.nixosModules.home-manager
      ../../hosts/vm-test
    ];
    kirios.templateStorage.enable = lib.mkForce false;
    kirios.profile = {
      enable = true;
      users.kirios.stage = fixtures + "/stages/personal";
    };
    specialisation.updated.configuration.kirios.profile.users.kirios.stage = lib.mkForce (
      fixtures + "/stages/updated"
    );
    specialisation.collides.configuration.kirios.profile.users.kirios.stage = lib.mkForce (
      fixtures + "/stages/collides"
    );
    specialisation.layered.configuration.kirios.profile.users.kirios.stage = lib.mkForce (
      fixtures + "/stages/layered"
    );
    security.pki.certificateFiles = [ "${certificate}/cert.pem" ];
    environment.systemPackages = [
      pkgs.expect
      pkgs.openssh
    ];
    # This machine's store holds only its own closure.
    environment.etc.kirios-fixtures.source = fixtures;
    boot.loader.timeout = lib.mkForce 1;
    virtualisation = {
      fileSystems."/boot".options = self.nixosConfigurations.vm-test.config.fileSystems."/boot".options;
      useBootLoader = true;
      useEFIBoot = true;
      directBoot.enable = false;
      memorySize = 2048;
      cores = 2;
      diskSize = 8192;
      graphics = false;
    };
  };
  testScript = ''
    fixtures = "${fixtures}"
    schema_path = "${../../contracts/sync.schema.json}"
    secrets_schema_path = "${../../contracts/secrets.schema.json}"
  ''
  + builtins.readFile ./sync.py;
}
