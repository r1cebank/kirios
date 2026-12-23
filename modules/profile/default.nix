# Restricted personal profile adapter (ADR 0026, ADR 0029). An administrator binds a
# stage written by `kirictl profile stage` to a local user. The stage is
# re-validated here against the shared catalogue, including each file's hash,
# and mapped only onto home.packages and home.file. No value from a stage is
# evaluated as Nix or used as an option path.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.kirios.profile;
  catalogue = lib.importJSON ../../contracts/profile-catalogue.json;
  platform = pkgs.stdenv.hostPlatform;
  tools = import ../../tools/package.nix {
    inherit pkgs;
    src = ../..;
  };

  validPath =
    value:
    builtins.isString value
    && builtins.stringLength value <= 200
    && builtins.match "[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*" value != null
    && lib.all (part: part != "." && part != ".." && part != ".git") (lib.splitString "/" value);
  validName =
    value: builtins.isString value && builtins.match "[a-z0-9][a-z0-9-]{0,39}" value != null;
  validSha = value: builtins.isString value && builtins.match "[0-9a-f]{64}" value != null;
  validRevision =
    value: value == null || (builtins.isString value && builtins.match "[0-9a-f]{7,64}" value != null);
  validHost =
    value:
    value == null
    || (
      builtins.isString value
      && builtins.stringLength value <= 63
      && builtins.match "[a-z0-9]([a-z0-9-]*[a-z0-9])?" value != null
    );
  hostName = lib.toLower config.networking.hostName;
  under =
    target: root:
    if lib.hasSuffix "/" root then lib.hasPrefix root target && target != root else target == root;
  reserved =
    target: lib.any (root: under target root || target == lib.removeSuffix "/" root) catalogue.reserved;
  allowedTarget =
    target: validPath target && !reserved target && lib.any (under target) catalogue.fileRoots;
  sameKeys =
    value: keys: builtins.isAttrs value && lib.sort lib.lessThan (builtins.attrNames value) == keys;
  available =
    name:
    let
      attribute = catalogue.packages.${name};
    in
    pkgs ? ${attribute} && lib.meta.availableOn platform pkgs.${attribute};

  # Returns the checked profile, or null with the list of failed rules.
  inspect =
    user: binding:
    let
      stage = binding.stage;
      manifest = lib.importJSON (stage + "/manifest.json");
      packages = manifest.packages or null;
      files = manifest.files or null;
      fileOk =
        file:
        sameKeys file [
          "bytes"
          "sha256"
          "target"
        ]
        && allowedTarget file.target
        && validSha file.sha256
        && builtins.isInt file.bytes
        && builtins.pathExists (stage + "/files/${file.sha256}")
        && builtins.hashFile "sha256" (stage + "/files/${file.sha256}") == file.sha256;
      targets = map (file: file.target) files;
      nested = lib.any (a: lib.any (b: lib.hasPrefix "${a}/" b) targets) targets;
      # Content rules only. The user check reads users.users, which Home
      # Manager derives from home-manager.users, so it may gate the assertion
      # but never the generated content.
      rules = {
        "manifest has exactly the v1 fields" = sameKeys manifest [
          "contentSha256"
          "files"
          "host"
          "name"
          "packages"
          "privateRevision"
          "revision"
          "schemaVersion"
        ];
        "schema version is 1" = (manifest.schemaVersion or null) == 1;
        "name is valid" = validName (manifest.name or null);
        "content hash is valid" = validSha (manifest.contentSha256 or null);
        "revision is valid" = validRevision (manifest.revision or null);
        "private revision is valid" = validRevision (manifest.privateRevision or null);
        "host is valid" = validHost (manifest.host or null);
        "packages are catalogued and unique" =
          builtins.isList packages
          && builtins.length packages <= 64
          && lib.all (name: builtins.isString name && catalogue.packages ? ${name}) packages
          && lib.unique packages == packages;
        "files are allowed, present and match their hashes" =
          builtins.isList files && builtins.length files <= 64 && lib.all fileOk files;
        "targets are unique and not nested" =
          builtins.isList files && lib.all fileOk files && lib.unique targets == targets && !nested;
      };
      contentFailed = lib.attrNames (lib.filterAttrs (_: ok: !ok) rules);
      userOk = config.users.users ? ${user} && config.users.users.${user}.isNormalUser;
      # A profile that distinguishes hosts is staged for one of them.
      hostOk = (manifest.host or null) == null || manifest.host == hostName;
    in
    {
      failed =
        lib.optional (!userOk) "user is a normal local user"
        ++ lib.optional (!hostOk) "stage was made for this host"
        ++ contentFailed;
      profile = if contentFailed == [ ] then manifest // { inherit stage; } else null;
    };

  # Keys come from the binding option alone: Home Manager derives users.users
  # from home-manager.users, so keys must not depend on validation results.
  inspected = lib.mapAttrs inspect cfg.users;
in
{
  options.kirios.profile = {
    enable = lib.mkEnableOption "restricted personal profiles bound by the administrator";
    users = lib.mkOption {
      default = { };
      description = "Profile stages bound to local users. Each stage is a directory written by `kirictl profile stage`; its contents enter the world-readable Nix store.";
      type = lib.types.attrsOf (
        lib.types.submodule {
          options.stage = lib.mkOption {
            type = lib.types.path;
            description = "Stage directory containing manifest.json and files/.";
          };
        }
      );
    };
  };

  config = lib.mkMerge [
    {
      assertions = [
        {
          assertion = cfg.enable || cfg.users == { };
          message = "kirios.profile.users is set but kirios.profile.enable is false.";
        }
      ];
    }
    (lib.mkIf cfg.enable {
      assertions = lib.mapAttrsToList (user: result: {
        assertion = result.failed == [ ];
        message = "KiriOS profile for ${user} refused: ${lib.concatStringsSep "; " result.failed}.";
      }) inspected;

      environment.systemPackages = lib.mkIf (cfg.users != { }) [ tools ];

      home-manager.users = lib.mapAttrs (
        _: result:
        let
          profile = result.profile;
        in
        lib.mkIf (profile != null) {
          home.stateVersion = lib.mkDefault "26.05";
          home.packages = map (name: pkgs.${catalogue.packages.${name}}) (
            lib.filter available profile.packages
          );
          home.file = lib.listToAttrs (
            map (
              file: lib.nameValuePair file.target { source = profile.stage + "/files/${file.sha256}"; }
            ) profile.files
          );
        }
      ) inspected;

      environment.etc = lib.mapAttrs' (
        user: result:
        let
          profile = result.profile;
        in
        lib.nameValuePair "kirios/profiles/${user}.json" (
          lib.mkIf (profile != null) {
            mode = "0444";
            text = builtins.toJSON {
              schemaVersion = 1;
              inherit user;
              inherit (profile)
                name
                contentSha256
                revision
                privateRevision
                host
                ;
              packages = lib.filter available profile.packages;
              excludedPackages = lib.filter (name: !available name) profile.packages;
              targets = map (file: file.target) profile.files;
            };
          }
        )
      ) inspected;
    })
  ];
}
