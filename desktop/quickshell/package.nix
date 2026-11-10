{ pkgs }:
pkgs.stdenvNoCC.mkDerivation {
  pname = "kirios-shell";
  version = "0.1.0";
  src = ./ui;
  dontBuild = true;
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/share/kirios-shell"
    cp -r . "$out/share/kirios-shell/"
    runHook postInstall
  '';
  meta = {
    description = "Kiri Shell panel and application launcher";
    platforms = pkgs.lib.platforms.linux;
  };
}
