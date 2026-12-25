{
  description = "Halid: turns camera-scanned film negatives into positives, a whole roll at a time";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
      ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAll (pkgs: {
        halid = pkgs.callPackage ./nix/package.nix { };
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.halid;
      });

      overlays.default = final: _: { halid = final.callPackage ./nix/package.nix { }; };

      formatter = forAll (pkgs: pkgs.nixfmt);
    };
}
