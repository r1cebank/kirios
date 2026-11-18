{
  pkgs,
  welcomeEnable ? true,
}:
let
  tools = import ../../tools/package.nix {
    inherit pkgs;
    src = ../..;
  };
in
pkgs.stdenvNoCC.mkDerivation {
  pname = "kirios-shell";
  version = "0.1.0";
  src = ./ui;
  dontBuild = true;
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/share/kirios-shell"
    cp -r . "$out/share/kirios-shell/"
    chmod -R u+w "$out/share/kirios-shell"
    cp ${../theme/defaults.json} "$out/share/kirios-shell/defaults.json"
    cp ${../theme/tokens.json} "$out/share/kirios-shell/tokens.json"
    cp ${
      pkgs.writeText "kirios-shell-settings.json" (builtins.toJSON { welcomeEnabled = welcomeEnable; })
    } "$out/share/kirios-shell/settings.json"
    substituteInPlace "$out/share/kirios-shell/Preferences.qml" \
      --replace-fail '@kirictl@' '${tools}/bin/kirictl'
    substituteInPlace "$out/share/kirios-shell/Welcome.qml" \
      --replace-fail '@kirictl@' '${tools}/bin/kirictl'
    substituteInPlace "$out/share/kirios-shell/Tasks.qml" \
      --replace-fail '@kirictl@' '${tools}/bin/kirictl'
    runHook postInstall
  '';
  meta = {
    description = "Kiri Shell panel and application launcher";
    platforms = pkgs.lib.platforms.linux;
  };
}
