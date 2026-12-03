{
  description = "imperfect";

  inputs = {
    nixpkgs.url     = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    flakes.url      = "github:systemic-engineering/flakes";
    flakes.inputs.nixpkgs.follows = "nixpkgs";
    flakes.inputs.flake-utils.follows = "flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils, flakes }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
        inherit (pkgs) lib;
        fs = lib.fileset;
        rust = flakes.lib.${system}.rust;
        llvm = pkgs.llvmPackages.llvm;

        # What the test suite compiles and reads: the manifests, the lock,
        # the crate, its macros, its tests and its bench (declared in
        # Cargo.toml, so cargo wants the file).
        testSrc = fs.toSource {
          root = ./.;
          fileset = fs.unions [
            ./Cargo.toml
            ./Cargo.lock
            ./src
            ./tests
            ./benches
            ./macros/Cargo.toml
            ./macros/src
          ];
        };

        # ── Coverage (docs/coverage.md) ────────────────────────────────────
        # One instrumented run of every test, with every feature (terni's
        # features are additive, so --all-features compiles every line).
        # --remap-path-prefix makes the SF: paths relative to the crate root
        # (src/lib.rs), the form nix/coverage-skips.sh reads.
        coverageRun = pkgs.stdenv.mkDerivation {
          pname = "terni-coverage-run";
          version = (lib.importTOML ./Cargo.toml).package.version;
          src = testSrc;
          cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./Cargo.lock; };
          nativeBuildInputs = [
            pkgs.rustPlatform.cargoSetupHook
            pkgs.cargo
            pkgs.rustc
            pkgs.cargo-llvm-cov
            llvm
          ] ++ lib.optionals pkgs.stdenv.hostPlatform.isDarwin [ pkgs.libiconv ];
          LLVM_COV = "${llvm}/bin/llvm-cov";
          LLVM_PROFDATA = "${llvm}/bin/llvm-profdata";
          buildPhase = ''
            runHook preBuild
            cargo llvm-cov --offline --locked --all-features \
              --remap-path-prefix --lcov --output-path cov.lcov
            runHook postBuild
          '';
          installPhase = ''
            cp cov.lcov $out
          '';
        };
      in {
        # The ledger: every line under src/ ran, or is named by a skip with
        # a category and a reason; no percentage (standing-002, rules 3
        # and 5). $out/skips.txt is the ledger, $out/summary.txt the verdict.
        checks.coverage = pkgs.runCommand "terni-coverage" { } ''
          mkdir -p $out
          bash ${./nix/coverage-skips.sh} ${coverageRun} ${testSrc} src \
            > $out/skips.txt 2> $out/summary.txt || { cat $out/summary.txt >&2; exit 1; }
          cat $out/summary.txt >&2
        '';

        # The filter itself, on tiny lcov + source pairs
        # (nix/coverage-fixtures/<case>/: cov.lcov, the sources, expect, and
        # optionally the prefix and the exact ledger): the accepted ones pass
        # with their ledger, each refused one fails for its own reasons.
        checks.coverage-skips = pkgs.runCommand "terni-coverage-skips" { } ''
          bash ${./nix/coverage-skips-test.sh} ${./nix/coverage-skips.sh} ${./nix/coverage-fixtures}
          touch $out
        '';

        devShells.default = pkgs.mkShell {
          buildInputs = [
            pkgs.git pkgs.just pkgs.jq
            pkgs.openssl pkgs.zlib
            pkgs.gfortran
          ] ++ rust.rustTools
            ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isDarwin [
            pkgs.libiconv
          ];
          shellHook = ''
            export LANG=en_US.UTF-8
          '' + rust.rustHook;
        };
      });
}
