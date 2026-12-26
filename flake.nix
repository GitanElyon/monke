{
  description = "return to monke with tui typing tests";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    naersk.url = "github:nix-community/naersk";
  };

  outputs = { self, nixpkgs, flake-utils, naersk }: flake-utils.lib.eachDefaultSystem ( system:
    let
      pkgs = nixpkgs.legacyPackages.${system};
      naersk' = pkgs.callPackage naersk { };
    in
    {
      packages.default = naersk'.buildPackage {
        pname = "monke";
        src = ./.;
      };

      devShells.default = pkgs.mkShell {
        nativeBuildInputs = with pkgs; [
          rustc
          cargo
          clippy
          rust-analyzer
          rustfmt
          pkg-config
        ];
      };
    }
  );
}
