{
  lib,
  rustPlatform,
  cargo-tauri,
  fetchPnpmDeps,
  pnpmConfigHook,
  pnpm,
  nodejs_26,
  pkg-config,
  wrapGAppsHook4,
  webkitgtk_4_1,
}:

let
  root = ../.;
  src = lib.fileset.toSource {
    inherit root;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../crates
      ../app
      ../CHANGELOG.md
      ../LICENSE-MIT
      ../LICENSE-APACHE
      (lib.fileset.difference ../ui (
        lib.fileset.unions [
          (lib.fileset.maybeMissing ../ui/node_modules)
          (lib.fileset.maybeMissing ../ui/dist)
        ]
      ))
    ];
  };
in
rustPlatform.buildRustPackage (finalAttrs: {
  pname = "halid";
  inherit ((lib.importTOML ../Cargo.toml).workspace.package) version;
  inherit src;

  cargoLock.lockFile = ../Cargo.lock;

  pnpmRoot = "ui";
  pnpmDeps = fetchPnpmDeps {
    inherit (finalAttrs) pname version src;
    sourceRoot = "${finalAttrs.src.name}/ui";
    fetcherVersion = 5;
    hash = "sha256-Y9Fr8S7OGiXFYs+4PaND3AcXio8t/ad6cQVGAEvQVfM=";
  };

  nativeBuildInputs = [
    cargo-tauri.hook
    nodejs_26
    pnpm
    pnpmConfigHook
    pkg-config
    wrapGAppsHook4
  ];

  buildInputs = [
    webkitgtk_4_1
  ];

  buildAndTestSubdir = "app";

  # Paths from app/, where cargo-tauri.hook runs; no updater key, as Nix updates Halid (NFR-DIST-02).
  tauriBuildFlags = [
    "--config"
    "tauri.release.conf.json"
    "--config"
    (builtins.toJSON { plugins.updater.pubkey = ""; })
  ];

  preBuild = ''
    node ui/scripts/notices.mjs
  '';

  # The tests run in CI (`just check`), on the same sources.
  doCheck = false;

  meta = {
    description = "Turns camera-scanned film negatives into positives, a whole roll at a time";
    homepage = "https://github.com/halid-app/halid";
    changelog = "https://github.com/halid-app/halid/blob/v${finalAttrs.version}/CHANGELOG.md";
    license = with lib.licenses; [
      mit
      asl20
      lgpl21Only
    ];
    mainProgram = "halid-app";
    platforms = lib.platforms.linux;
  };
})
