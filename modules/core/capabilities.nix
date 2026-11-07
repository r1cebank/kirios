{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.kirios.capabilities;
  x86 = pkgs.stdenv.hostPlatform.system == "x86_64-linux";
  nvidia = builtins.elem "nvidia" config.services.xserver.videoDrivers;
in
{
  options.kirios.capabilities = {
    enable = lib.mkEnableOption "KiriOS architecture and hardware safety checks";
    graphicsVerified = lib.mkEnableOption "explicitly verified host graphics support";
    nvidiaVerified = lib.mkEnableOption "explicitly verified NVIDIA hardware and driver selection";
    allowExperimentalKernel = lib.mkEnableOption "tested, reversible nonbaseline kernels on x86_64";
  };
  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = !config.programs.steam.enable || (x86 && cfg.graphicsVerified);
        message = "KiriOS: Steam requires x86_64-linux and verified graphics.";
      }
      {
        assertion = !nvidia || (x86 && cfg.nvidiaVerified);
        message = "KiriOS: NVIDIA requires x86_64-linux and verified NVIDIA hardware.";
      }
      {
        assertion = !cfg.allowExperimentalKernel || x86;
        message = "KiriOS: experimental kernels are restricted to x86_64-linux.";
      }
      {
        assertion =
          cfg.allowExperimentalKernel
          || config.boot.kernelPackages.kernel.drvPath == pkgs.linuxPackages.kernel.drvPath;
        message = "KiriOS: a nonbaseline kernel requires the experimental-kernel flag and recovery testing.";
      }
    ];
  };
}
