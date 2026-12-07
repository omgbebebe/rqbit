{
  description = "rqbit - a bittorrent client with an HTTP API and web UI";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = import nixpkgs { inherit system; };

        version = "9.1.0";

        webui = pkgs.buildNpmPackage {
          pname = "rqbit-webui";
          inherit version;
          src = ./.;
          npmWorkspace = "rqbit-webui";
          npmDepsHash = "sha256-4q8u2B3HB19mBaEAVl9EDtt38e8aYHpUMADNaT98P7M=";

          installPhase = ''
            runHook preInstall
            cp -r crates/librqbit/webui/dist $out
            runHook postInstall
          '';
        };

        rqbit = pkgs.rustPlatform.buildRustPackage {
          pname = "rqbit";
          inherit version;
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = [
            pkgs.pkg-config
            pkgs.cmake
          ];
          buildInputs = [ pkgs.openssl ];

          env.RQBIT_WEBUI_SKIP_BUILD = "1";

          # cargo-setup-hook exports AWS_LC_SYS_USE_SYSTEM=1, but we have no
          # system aws-lc; build it from source instead.
          preBuild = ''
            unset AWS_LC_SYS_USE_SYSTEM
          '';

          postPatch = ''
            rm -rf crates/librqbit/webui/dist
            cp -r ${webui} crates/librqbit/webui/dist
          '';

          # Tests require network access and long-running e2e setups.
          doCheck = false;

          meta = {
            description = "A bittorrent client and library in Rust";
            homepage = "https://github.com/ikatson/rqbit";
            license = pkgs.lib.licenses.asl20;
            mainProgram = "rqbit";
          };
        };
      in
      {
        packages = {
          inherit rqbit webui;
          default = rqbit;
        };

        devShells.default = pkgs.mkShell {
          inputsFrom = [ rqbit ];
          packages = with pkgs; [
            cargo
            rustc
            clippy
            rustfmt
            rust-analyzer
            nodejs
          ];
        };

        formatter = pkgs.nixfmt-rfc-style;
      }
    );
}
